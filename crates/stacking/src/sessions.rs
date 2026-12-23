//! Capture sessions (Swift: `Sessions.swift`, SIDEREA-96/105). A session is one capture night of lights. This file holds the
//! stored shape (`CaptureScope`, `CaptureSession`); the logic that lists and manages sessions is written by the sessions agent
//! as `impl FrameProject` blocks below the stubs.

use crate::l10n::tr;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::frame_project::{FrameEntry, FrameProject};
use crate::session_calibration::SessionMap;
use crate::stacking_session::FrameGroup;
use crate::time::{CaptureTime, Moment, Zone, is_night};

/// Where a frame belongs: to all sessions, or to one session or several. A light is always in exactly one session; flats, darks
/// and bias are in All Sessions unless the user assigned them to a set of sessions (SIDEREA-105).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct CaptureScope {
    /// The sessions (`CaptureSession::id`) the frame counts for; empty for All Sessions.
    pub session_ids: BTreeSet<String>,
}

impl CaptureScope {
    /// The text the manifest stores for All Sessions; a session is stored by its id, which is never this word.
    pub const ALL_VALUE: &'static str = "all";
    /// The separator of a set of sessions in `key`.
    pub const KEY_SEPARATOR: &'static str = "+";

    pub fn new(session_ids: BTreeSet<String>) -> CaptureScope {
        CaptureScope { session_ids }
    }

    /// Swift: `CaptureScope.all`.
    pub fn all() -> CaptureScope {
        CaptureScope::default()
    }

    /// Swift: `CaptureScope.session(_:)`.
    pub fn session(id: impl Into<String>) -> CaptureScope {
        CaptureScope {
            session_ids: BTreeSet::from([id.into()]),
        }
    }

    /// Reads the manifest text of a frame's `session` field (Swift: `init(manifestValue:)`).
    pub fn from_manifest_value(value: &str) -> CaptureScope {
        if value == Self::ALL_VALUE {
            CaptureScope::all()
        } else {
            CaptureScope::session(value)
        }
    }

    pub fn is_all(&self) -> bool {
        self.session_ids.is_empty()
    }

    /// The session when the scope is exactly one; `None` for All Sessions and for several.
    pub fn single_session(&self) -> Option<&str> {
        if self.session_ids.len() == 1 {
            self.session_ids.iter().next().map(String::as_str)
        } else {
            None
        }
    }

    /// Whether the frame counts for this session. All Sessions names none: it is the absence of an assignment.
    pub fn contains(&self, session: &str) -> bool {
        self.session_ids.contains(session)
    }

    /// The same scope with `id` taken out, or replaced by `target`; a scope that is left without a session is All Sessions.
    pub fn replacing(&self, id: &str, target: Option<&str>) -> CaptureScope {
        if !self.session_ids.contains(id) {
            return self.clone();
        }
        let mut ids = self.session_ids.clone();
        ids.remove(id);
        if let Some(target) = target {
            ids.insert(target.to_string());
        }
        CaptureScope { session_ids: ids }
    }

    /// Whether every session of the scope is in `excluded`: a frame of such a scope is left out of the stack with them. All
    /// Sessions is never out.
    pub fn is_out(&self, excluded: &BTreeSet<String>) -> bool {
        !self.is_all() && self.session_ids.is_subset(excluded)
    }

    /// The ids in a stable order (sorted as text), which the manifest writes and `key` joins.
    pub fn sorted_ids(&self) -> Vec<String> {
        self.session_ids.iter().cloned().collect()
    }

    /// One text for the scope that does not depend on the language or on any name: "all", the session's id, or the ids of a set
    /// sorted and joined with "+". Master slots, step ids (and with them cache folders) and node ids use it.
    pub fn key(&self) -> String {
        if self.is_all() {
            Self::ALL_VALUE.to_string()
        } else {
            self.sorted_ids().join(Self::KEY_SEPARATOR)
        }
    }

    /// The sessions a key names (Swift: `ids(ofKey:)`).
    pub fn ids_of_key(key: &str) -> Vec<String> {
        key.split(Self::KEY_SEPARATOR)
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect()
    }
}

/// One capture night, or a session the user made by hand. The `id` never changes: frames and (later) stacking settings refer to
/// it, whatever the session is called. Derived sessions have no record in the manifest until the user renames them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CaptureSession {
    /// "night-2026-04-20" for the night of that evening, "nodate" for frames without a readable DATE-OBS, "manual-<uuid>" for a
    /// session made by hand.
    pub id: String,
    /// The evening the night began, "yyyy-MM-dd"; `None` for "No Date" and for sessions made by hand.
    pub night: Option<String>,
    /// A name the user gave; replaces the date in the title.
    pub name: Option<String>,
    /// Left out of the stack as a whole (SIDEREA-98): its lights and the calibration frames assigned to it are not stacked.
    pub is_excluded: bool,
    /// Free text about the session (SIDEREA-109). `None` while there is none.
    pub notes: Option<String>,
}

impl CaptureSession {
    pub const NO_DATE_ID: &'static str = "nodate";
    pub const NIGHT_PREFIX: &'static str = "night-";

    /// A session with only an id (Swift: `CaptureSession(id:)`).
    pub fn new(id: impl Into<String>) -> CaptureSession {
        CaptureSession {
            id: id.into(),
            night: None,
            name: None,
            is_excluded: false,
            notes: None,
        }
    }

    pub fn night_id(night: &str) -> String {
        format!("{}{night}", Self::NIGHT_PREFIX)
    }

    /// The night (`yyyy-MM-dd`) of a session id like "night-2026-04-20"; `None` for a session made by hand and for "nodate".
    pub fn night_of_id(id: &str) -> Option<String> {
        let night = id.strip_prefix(Self::NIGHT_PREFIX)?;
        is_night(night).then(|| night.to_string())
    }

    /// The session of frames that have no readable DATE-OBS (Swift: `noDate`).
    pub fn no_date() -> CaptureSession {
        CaptureSession::new(Self::NO_DATE_ID)
    }

    /// The session as the names of master files and library entries carry it: the name the user gave, else the evening as
    /// "2026-04-20", else "No Date". The same in every language.
    pub fn file_label(&self) -> String {
        if let Some(name) = self
            .name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            return name.to_string();
        }
        if let Some(night) = self.night.as_deref()
            && night.chars().count() == 10
            && CaptureTime::parse(night).is_some()
        {
            return night.to_string();
        }
        if self.id == Self::NO_DATE_ID {
            tr("No Date")
        } else {
            self.id.clone()
        }
    }

    /// The name, else the evening's date ("20 Apr 2026"), else "No Date" (Swift: `title(locale:)`, English only here).
    pub fn title(&self) -> String {
        if let Some(name) = self
            .name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            return name.to_string();
        }
        if let Some(text) = self
            .night
            .as_deref()
            .and_then(CaptureTime::display_date_of_night)
        {
            return text;
        }
        if self.id == Self::NO_DATE_ID {
            tr("No Date")
        } else {
            self.id.clone()
        }
    }
}

// MARK: - FrameProject: scopes and the session list (SIDEREA-96/105)

/// How a selection of frames is put into sessions (SIDEREA-105). Lights, and unsorted frames that default to their night, are in
/// exactly one session. Flats, darks and bias are in All Sessions or in a set of sessions, so a click on a session adds it to or
/// takes it out of that set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionChoiceMode {
    Single,
    Several,
}

/// Where a scope stands in a list (Swift: `SessionSortKey`): the fields compare in this order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionSortKey {
    pub rank: u8,
    pub night: String,
    pub index: usize,
}

impl FrameProject {
    /// A night or "No Date": a session the project derives from the headers, which has a record only while the user changed it.
    pub fn is_derived(id: &str) -> bool {
        id == CaptureSession::NO_DATE_ID || id.starts_with(CaptureSession::NIGHT_PREFIX)
    }

    /// The night of a moment as the session scope of its lights ("No Date" without a readable DATE-OBS). A camera RAW frame's
    /// DATE-OBS is the camera's wall clock, not UTC, so its night is read without the project's time zone.
    pub fn night_scope(
        &self,
        captured_at: Option<Moment>,
        uses_camera_clock: bool,
    ) -> CaptureScope {
        let Some(captured_at) = captured_at else {
            return CaptureScope::session(CaptureSession::NO_DATE_ID);
        };
        let night = if uses_camera_clock {
            CaptureTime::night_of(captured_at, &Zone::utc())
        } else {
            CaptureTime::night_of(captured_at, &self.time_zone)
        };
        CaptureScope::session(CaptureSession::night_id(&night))
    }

    /// The scope a frame follows when the user assigned none: lights and unsorted frames belong to the session of their night,
    /// flats, darks and bias to all sessions (SIDEREA-105; a flat of another night is not a session of its own).
    pub fn default_scope(
        &self,
        group: FrameGroup,
        captured_at: Option<Moment>,
        uses_camera_clock: bool,
    ) -> CaptureScope {
        match group {
            FrameGroup::Darks | FrameGroup::Flats | FrameGroup::Bias => CaptureScope::all(),
            FrameGroup::Lights | FrameGroup::Unsorted => {
                self.night_scope(captured_at, uses_camera_clock)
            }
        }
    }

    /// What the user assigned if that is valid for the frame, else the default rule: a light is in exactly one session, so an
    /// assignment to All Sessions or to several (which a manifest or a caller could hold) does not count for it.
    fn resolved_scope(
        &self,
        group: FrameGroup,
        url: &Path,
        captured_at: Option<Moment>,
        uses_camera_clock: bool,
    ) -> CaptureScope {
        if let Some(assigned) = self.capture_scopes.get(url) {
            match group {
                FrameGroup::Lights | FrameGroup::Unsorted => {
                    if assigned.single_session().is_some() {
                        return assigned.clone();
                    }
                }
                FrameGroup::Darks | FrameGroup::Flats | FrameGroup::Bias => {
                    return assigned.clone();
                }
            }
        }
        self.default_scope(group, captured_at, uses_camera_clock)
    }

    /// The session, the sessions or "all sessions" a loaded frame belongs to: what the user assigned, else the default rule
    /// (Swift: `scope(of: entry)`).
    pub fn scope_of(&self, entry: &FrameEntry) -> CaptureScope {
        self.resolved_scope(
            entry.group,
            &entry.url,
            entry.captured_at,
            entry.uses_camera_clock,
        )
    }

    /// The scope of a loaded or missing frame of the project; `None` for a file that is not in it. A missing frame without an
    /// assignment follows its group alone, since its header cannot be read (Swift: `scope(ofURL:)`).
    pub fn scope_of_url(&self, url: &Path) -> Option<CaptureScope> {
        self.capture_scope_map().remove(url)
    }

    /// The scope of every frame, loaded and missing.
    pub fn capture_scope_map(&self) -> BTreeMap<PathBuf, CaptureScope> {
        let mut scopes = BTreeMap::new();
        for group in FrameGroup::ALL {
            for entry in self.entries_in(group) {
                scopes.insert(entry.url.clone(), self.scope_of(&entry));
            }
            for frame in self.missing_in(group) {
                scopes.insert(
                    frame.url.clone(),
                    self.resolved_scope(group, &frame.url, None, false),
                );
            }
        }
        scopes
    }

    /// The group of every frame, loaded and missing.
    pub fn frame_groups(&self) -> BTreeMap<PathBuf, FrameGroup> {
        let mut groups = BTreeMap::new();
        for group in FrameGroup::ALL {
            for frame in &self.session[group] {
                groups.insert(frame.url.clone(), group);
            }
            for frame in self.missing_in(group) {
                groups.insert(frame.url.clone(), group);
            }
        }
        groups
    }

    /// Puts the frames into a session or, for flats, darks and bias, into All Sessions or a set of sessions. A light takes only one
    /// session: All Sessions and a set are not valid for it and leave its assignment as it is. Files are not touched; a URL that
    /// is not in the project is ignored.
    pub fn assign(&mut self, urls: &BTreeSet<PathBuf>, scope: &CaptureScope) {
        let groups = self.frame_groups();
        for url in urls {
            match groups.get(url) {
                Some(FrameGroup::Lights | FrameGroup::Unsorted) => {
                    if scope.single_session().is_some() {
                        self.capture_scopes.insert(url.clone(), scope.clone());
                    }
                }
                // All Sessions is what a calibration frame is without an assignment.
                Some(FrameGroup::Darks | FrameGroup::Flats | FrameGroup::Bias) => {
                    if scope.is_all() {
                        self.capture_scopes.remove(url);
                    } else {
                        self.capture_scopes.insert(url.clone(), scope.clone());
                    }
                }
                None => {}
            }
        }
    }

    /// Takes back the assignment of these frames, so they follow the default rule again.
    pub fn use_night_of_capture(&mut self, urls: &BTreeSet<PathBuf>) {
        for url in urls {
            self.capture_scopes.remove(url);
        }
    }

    /// Whether a click on a session of the submenu replaces the frames' session (`Single`, as soon as the selection holds a light or
    /// an unsorted frame) or adds it to or takes it out of their set (`Several`: only flats, darks and bias).
    pub fn choice_mode(&self, urls: &BTreeSet<PathBuf>) -> SessionChoiceMode {
        let groups = self.frame_groups();
        let known: Vec<FrameGroup> = urls
            .iter()
            .filter_map(|url| groups.get(url).copied())
            .collect();
        let only_calibration = !known.is_empty()
            && known.iter().all(|group| {
                matches!(
                    group,
                    FrameGroup::Darks | FrameGroup::Flats | FrameGroup::Bias
                )
            });
        if only_calibration {
            SessionChoiceMode::Several
        } else {
            SessionChoiceMode::Single
        }
    }

    /// A click on a session in the submenu. With `Single` the frames go into that session. With `Several` the session is taken out
    /// of the frames' sets when every selected frame has it, else added to the set of each (All Sessions becomes just this
    /// session); a set that loses its last session is All Sessions again.
    pub fn choose(&mut self, session_id: &str, urls: &BTreeSet<PathBuf>) {
        match self.choice_mode(urls) {
            SessionChoiceMode::Single => {
                self.assign(urls, &CaptureScope::session(session_id));
            }
            SessionChoiceMode::Several => {
                let scopes = self.capture_scope_map();
                let selected: Vec<&PathBuf> = urls
                    .iter()
                    .filter(|url| scopes.contains_key(*url))
                    .collect();
                let remove = !selected.is_empty()
                    && selected.iter().all(|url| scopes[*url].contains(session_id));
                for url in selected {
                    let mut ids = scopes[url].session_ids.clone();
                    if remove {
                        ids.remove(session_id);
                    } else {
                        ids.insert(session_id.to_string());
                    }
                    if ids.is_empty() {
                        self.capture_scopes.remove(url);
                    } else {
                        self.capture_scopes
                            .insert(url.clone(), CaptureScope::new(ids));
                    }
                }
            }
        }
    }

    /// Makes a session by hand, empty until frames are assigned to it. `id` is generated unless a caller needs a fixed one
    /// (`generated_session_id`).
    pub fn add_session(&mut self, name: &str, id: Option<String>) -> CaptureSession {
        let mut session = CaptureSession::new(id.unwrap_or_else(generated_session_id));
        session.name = Some(name.trim().to_string());
        self.capture_sessions.push(session.clone());
        session
    }

    /// Makes an empty session by hand with a name and gives it an id of its own; `None`, and nothing made, for a blank name.
    pub fn new_session(&mut self, name: &str) -> Option<String> {
        if name.trim().is_empty() {
            return None;
        }
        Some(self.add_session(name, None).id)
    }

    /// The record of a session: the project's own if it has one, else what its id says.
    pub fn capture_session_with_id(&self, id: &str) -> CaptureSession {
        if let Some(stored) = self
            .capture_sessions
            .iter()
            .find(|session| session.id == id)
        {
            return stored.clone();
        }
        if id == CaptureSession::NO_DATE_ID {
            return CaptureSession::no_date();
        }
        if let Some(night) = id.strip_prefix(CaptureSession::NIGHT_PREFIX) {
            let mut session = CaptureSession::new(id);
            session.night = Some(night.to_string());
            return session;
        }
        CaptureSession::new(id)
    }

    /// Where a scope stands in a list: All Sessions first, then the nights by date, then sessions made by hand in the order they
    /// were made, then "No Date", then sets of several sessions.
    pub fn sort_key_of(&self, scope: &CaptureScope) -> SessionSortKey {
        let key = |rank: u8, night: String, index: usize| SessionSortKey { rank, night, index };
        if scope.is_all() {
            return key(0, String::new(), 0);
        }
        let Some(id) = scope.single_session() else {
            return key(4, scope.key(), 0);
        };
        if id == CaptureSession::NO_DATE_ID {
            return key(3, String::new(), 0);
        }
        if let Some(night) = self.capture_session_with_id(id).night {
            return key(1, night, 0);
        }
        let index = self
            .capture_sessions
            .iter()
            .position(|session| session.id == id)
            .unwrap_or(usize::MAX);
        key(2, String::new(), index)
    }

    /// The sessions of a scope in the order of the session list (Swift: `sessionIDs(of:)`).
    pub fn session_ids_of(&self, scope: &CaptureScope) -> Vec<String> {
        let mut ids = scope.sorted_ids();
        ids.sort_by_cached_key(|id| self.sort_key_of(&CaptureScope::session(id.clone())));
        ids
    }

    /// The sessions the lights are in, loaded or missing.
    pub fn light_session_ids(&self, scopes: &BTreeMap<PathBuf, CaptureScope>) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        let lights = self.session[FrameGroup::Lights]
            .iter()
            .map(|frame| &frame.url)
            .chain(
                self.missing_in(FrameGroup::Lights)
                    .into_iter()
                    .map(|frame| &frame.url),
            );
        for url in lights {
            if let Some(id) = scopes.get(url).and_then(CaptureScope::single_session) {
                ids.insert(id.to_string());
            }
        }
        ids
    }

    /// The sessions of the project: every night with lights in it, "No Date" if lights need it, and the sessions made by hand,
    /// empty or not. All Sessions is no session of its own, and neither is a night in which only flats, darks or bias were taken.
    pub fn session_list(&self) -> Vec<CaptureSession> {
        self.session_list_with(&self.capture_scope_map())
    }

    /// `session_list` for scopes the caller already has (Swift: `sessionList(scopes:)`).
    pub fn session_list_with(
        &self,
        scopes: &BTreeMap<PathBuf, CaptureScope>,
    ) -> Vec<CaptureSession> {
        let mut ids: Vec<String> = self
            .capture_sessions
            .iter()
            .filter(|session| !Self::is_derived(&session.id))
            .map(|session| session.id.clone())
            .collect();
        for id in self.light_session_ids(scopes) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let mut sessions: Vec<CaptureSession> = ids
            .iter()
            .map(|id| self.capture_session_with_id(id))
            .collect();
        sessions.sort_by_cached_key(|session| {
            self.sort_key_of(&CaptureScope::session(session.id.clone()))
        });
        sessions
    }

    /// "All Sessions", the session's name or date, or for a set of sessions their titles one after the other (Swift:
    /// `title(of:locale:)`, English only).
    pub fn title_of(&self, scope: &CaptureScope) -> String {
        if scope.is_all() {
            return tr("All Sessions");
        }
        self.session_ids_of(scope)
            .iter()
            .map(|id| self.capture_session_with_id(id).title())
            .collect::<Vec<_>>()
            .join(SessionMap::LIST_SEPARATOR)
    }
}

/// A fresh id for a session made by hand: "manual-" and a lower case UUID (version 4 layout) from the standard library's
/// randomly seeded hasher, so no random-number crate is needed. Unique in practice; a caller that needs a fixed id passes one.
fn generated_session_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let state = std::collections::hash_map::RandomState::new();
    let mut bytes = [0u8; 16];
    for (index, chunk) in bytes.chunks_mut(8).enumerate() {
        let mut hasher = state.build_hasher();
        hasher.write_usize(index);
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos()),
        );
        chunk.copy_from_slice(&hasher.finish().to_le_bytes());
    }
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "manual-{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn a_scope_knows_whether_it_is_all_one_or_several() {
        assert!(CaptureScope::all().is_all());
        assert_eq!(CaptureScope::all().single_session(), None);
        assert_eq!(CaptureScope::session("a").single_session(), Some("a"));
        let several = CaptureScope::new(ids(&["a", "b"]));
        assert_eq!(several.single_session(), None);
        assert!(!several.is_all() && several.contains("b") && !several.contains("c"));
    }

    #[test]
    fn the_key_is_all_or_the_sorted_ids_joined_by_plus() {
        assert_eq!(CaptureScope::all().key(), "all");
        assert_eq!(
            CaptureScope::session("night-2026-04-20").key(),
            "night-2026-04-20"
        );
        assert_eq!(
            CaptureScope::new(ids(&["night-2026-04-21", "night-2026-04-20"])).key(),
            "night-2026-04-20+night-2026-04-21"
        );
        assert_eq!(CaptureScope::ids_of_key("a++b+"), vec!["a", "b"]);
    }

    #[test]
    fn the_manifest_value_all_is_all_sessions() {
        assert!(CaptureScope::from_manifest_value("all").is_all());
        assert_eq!(
            CaptureScope::from_manifest_value("night-2026-04-20"),
            CaptureScope::session("night-2026-04-20")
        );
    }

    #[test]
    fn replacing_swaps_or_drops_a_session_and_an_empty_scope_is_all() {
        let scope = CaptureScope::new(ids(&["a", "b"]));
        assert_eq!(
            scope.replacing("a", Some("c")),
            CaptureScope::new(ids(&["b", "c"]))
        );
        assert_eq!(scope.replacing("a", None), CaptureScope::session("b"));
        assert_eq!(scope.replacing("z", Some("c")), scope);
        assert!(CaptureScope::session("a").replacing("a", None).is_all());
    }

    #[test]
    fn a_scope_is_out_only_when_every_session_of_it_is() {
        assert!(CaptureScope::session("a").is_out(&ids(&["a", "b"])));
        assert!(!CaptureScope::new(ids(&["a", "c"])).is_out(&ids(&["a", "b"])));
        assert!(!CaptureScope::all().is_out(&ids(&["a"])));
    }

    #[test]
    fn night_ids_carry_a_valid_night_only() {
        assert_eq!(CaptureSession::night_id("2026-04-20"), "night-2026-04-20");
        assert_eq!(
            CaptureSession::night_of_id("night-2026-04-20").as_deref(),
            Some("2026-04-20")
        );
        assert_eq!(CaptureSession::night_of_id("night-2026-13-20"), None);
        assert_eq!(CaptureSession::night_of_id("nodate"), None);
        assert_eq!(CaptureSession::night_of_id("manual-1"), None);
    }

    #[test]
    fn the_file_label_is_the_name_then_the_night_then_no_date() {
        let mut session = CaptureSession::new("night-2026-04-20");
        session.night = Some("2026-04-20".into());
        assert_eq!(session.file_label(), "2026-04-20");
        session.name = Some("  Haze  ".into());
        assert_eq!(session.file_label(), "Haze");
        session.name = Some("   ".into());
        assert_eq!(session.file_label(), "2026-04-20");
        assert_eq!(CaptureSession::no_date().file_label(), "No Date");
        assert_eq!(CaptureSession::new("manual-1").file_label(), "manual-1");
    }

    #[test]
    fn the_title_without_a_date_is_the_name_no_date_or_the_id() {
        assert_eq!(CaptureSession::no_date().title(), "No Date");
        assert_eq!(CaptureSession::new("manual-1").title(), "manual-1");
        let mut named = CaptureSession::new("manual-1");
        named.name = Some(" Second ".into());
        assert_eq!(named.title(), "Second");
    }
}
