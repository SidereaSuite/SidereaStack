//! Managing sessions (Swift: `SessionEditing.swift`, SIDEREA-98). Here only the key of a flat override; the edits are written by the sessions agent.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::calibration_sets::MasterSlot;
use crate::frame_project::FrameProject;
use crate::sessions::{CaptureScope, CaptureSession};
use crate::stacking_session::{FrameGroup, StackingSession};

/// Which lights an override is for: the session and the filter (compared trimmed and ignoring case; `None` for lights without
/// one). The lights of such a key run without a flat (`FrameProject::flat_overrides`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FlatOverrideKey {
    pub session: String,
    pub filter: Option<String>,
}

impl FlatOverrideKey {
    /// The filter is normalized like Swift does: trimmed, lowercased, `None` when empty.
    pub fn new(session: impl Into<String>, filter: Option<&str>) -> FlatOverrideKey {
        FlatOverrideKey {
            session: session.into(),
            filter: StackingSession::filter_label(filter).map(|label| label.to_lowercase()),
        }
    }
}

impl PartialOrd for FlatOverrideKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Swift: `(session, filter ?? "")` as a tuple.
impl Ord for FlatOverrideKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (&self.session, self.filter.as_deref().unwrap_or(""))
            .cmp(&(&other.session, other.filter.as_deref().unwrap_or("")))
    }
}

// MARK: - FrameProject: managing sessions (SIDEREA-98)
//
// Everything here is a pure edit of the `FrameProject`; frame files are never touched, and a session's id (which stacking caches
// by) never changes. Since SIDEREA-105 the calibration frames of a session are the flats, darks and bias assigned to it, alone or
// with other sessions (`CaptureScope`).

impl FrameProject {
    fn has_record(&self, id: &str) -> bool {
        self.capture_sessions.iter().any(|session| session.id == id)
    }

    /// Changes the record of a session, making one for a derived session that has none. A derived session whose record says
    /// nothing any more (no name, not excluded, no note) loses it again, so a project nobody changed writes nothing.
    fn update_record(&mut self, id: &str, change: impl FnOnce(&mut CaptureSession)) {
        let mut record = self.capture_session_with_id(id);
        change(&mut record);
        let keep = !Self::is_derived(id)
            || record.name.is_some()
            || record.is_excluded
            || record.notes.is_some();
        match self
            .capture_sessions
            .iter()
            .position(|session| session.id == id)
        {
            Some(index) => {
                if keep {
                    self.capture_sessions[index] = record;
                } else {
                    self.capture_sessions.remove(index);
                }
            }
            None => {
                if keep {
                    self.capture_sessions.push(record);
                }
            }
        }
    }

    /// Whether a session can be managed at all: it exists as a night, "No Date" or a record, and is not All Sessions.
    fn is_manageable(&self, id: &str) -> bool {
        id != CaptureScope::ALL_VALUE && (Self::is_derived(id) || self.has_record(id))
    }

    /// Whether a session may get a name or a note: it is in the list (`session_list`) — a night or "No Date" with lights in it, or a
    /// session made by hand. A derived id that is not listed (a night without lights, say the one a merge just emptied) gets no
    /// record, so a late edit of a window that has lost the session writes nothing.
    fn is_listed(&self, id: &str) -> bool {
        self.is_manageable(id) && self.session_list().iter().any(|session| session.id == id)
    }

    // MARK: Rename

    /// The name the user gave a session, if it has one; `None` while its title is the date of its night or "No Date".
    pub fn session_name(&self, id: &str) -> Option<String> {
        self.capture_session_with_id(id)
            .name
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
    }

    /// A night and a session made by hand can be renamed; "No Date" and All Sessions cannot.
    pub fn can_rename_session(&self, id: &str) -> bool {
        id != CaptureSession::NO_DATE_ID && self.is_manageable(id)
    }

    /// Names a session; the name replaces its date in titles. An empty name (or `None`) goes back to the date of a night; a session
    /// made by hand has no date to go back to and keeps its name. The id and with it the stacking caches stay as they are.
    pub fn rename_session(&mut self, id: &str, name: Option<&str>) {
        if !(self.can_rename_session(id) && self.is_listed(id)) {
            return;
        }
        let trimmed = name.map(str::trim).unwrap_or("");
        if trimmed.is_empty() && !Self::is_derived(id) {
            return;
        }
        self.update_record(id, |record| {
            record.name = (!trimmed.is_empty()).then(|| trimmed.to_string());
        });
    }

    // MARK: Notes

    /// The note of a session; empty while it has none.
    pub fn session_notes(&self, id: &str) -> String {
        self.capture_session_with_id(id).notes.unwrap_or_default()
    }

    /// Writes the note of a session (SIDEREA-109). The text is trimmed at both ends; nothing left removes the note, and with it the
    /// record of a night that has nothing else to say. A night with lights but without a record gets one, like when it is renamed;
    /// a night that is not in the list (`session_list`) gets none. The note stays when the session is renamed, is appended to the
    /// target's when the session is merged into it and goes with a deleted session.
    pub fn set_session_notes(&mut self, id: &str, text: Option<&str>) {
        if !self.is_listed(id) {
            return;
        }
        let trimmed = text.map(str::trim).unwrap_or("");
        self.update_record(id, |record| {
            record.notes = (!trimmed.is_empty()).then(|| trimmed.to_string());
        });
    }

    // MARK: Exclude

    pub fn is_session_excluded(&self, id: &str) -> bool {
        self.capture_sessions
            .iter()
            .find(|session| session.id == id)
            .is_some_and(|session| session.is_excluded)
    }

    /// Leaves a whole session out of the stack, or takes it back in. The frames' own `excluded` flags are not touched.
    pub fn set_session_excluded(&mut self, id: &str, is_excluded: bool) {
        if !self.is_manageable(id) || self.is_session_excluded(id) == is_excluded {
            return;
        }
        self.update_record(id, |record| record.is_excluded = is_excluded);
    }

    /// The frames of the sessions that are left out of the stack: the lights of those sessions, and the calibration frames
    /// assigned only to them. A flat assigned to an excluded session and to a stacked one stays and serves the stacked one.
    pub fn frames_of_excluded_sessions(&self) -> BTreeSet<PathBuf> {
        let excluded = self
            .capture_sessions
            .iter()
            .filter(|session| session.is_excluded)
            .map(|session| session.id.clone())
            .collect();
        self.frames_of_sessions_left_out(&excluded)
    }

    /// The frames of the sessions in `out`, by the rule of `frames_of_excluded_sessions` (also the one a stack variant applies to
    /// the sessions it does not choose; Swift: `framesOfSessions(leftOut:)`).
    pub fn frames_of_sessions_left_out(&self, out: &BTreeSet<String>) -> BTreeSet<PathBuf> {
        if out.is_empty() {
            return BTreeSet::new();
        }
        self.capture_scope_map()
            .into_iter()
            .filter(|(_, scope)| scope.is_out(out))
            .map(|(url, _)| url)
            .collect()
    }

    // MARK: Merge

    /// Moves every frame of a session, in all groups and loaded or missing, into another session as explicit assignments, and
    /// removes the source: its record goes (a renamed night is a plain night again, which has no lights now). A set of sessions that
    /// held the source holds the target instead (once, if it held that too). The source's note is put in front of the target's, a
    /// blank line between them. What was decided for the source follows the frames where the target has not decided for itself: a
    /// master chosen for one of its slots goes to the same slot of the target, a choice to run a filter without a flat to the same
    /// filter — but only where the target had no flat for it before the merge (`FrameSets::flat_set_in_session`), else the lights of the
    /// target keep the flat they had and the choice is dropped; otherwise the source's decision is dropped, because the session it
    /// was for is gone.
    pub fn merge_session(&mut self, id: &str, target: &str) {
        if id == target || !self.is_manageable(id) || !self.is_manageable(target) {
            return;
        }
        let before = self.stacked_session().frame_sets();
        if let Some(note) = self.capture_session_with_id(id).notes {
            self.update_record(target, |record| {
                record.notes = Some(match record.notes.take() {
                    Some(existing) => format!("{note}\n\n{existing}"),
                    None => note,
                });
            });
        }
        let moved: Vec<(PathBuf, CaptureScope)> = self
            .capture_scope_map()
            .into_iter()
            .filter(|(_, scope)| scope.contains(id))
            .collect();
        for (url, scope) in moved {
            self.capture_scopes
                .insert(url, scope.replacing(id, Some(target)));
        }
        self.capture_sessions.retain(|session| session.id != id);
        self.forget_flat_choices(id, Some(target), |filter| {
            before.flat_set_in_session(filter, Some(target)).is_some()
        });
        self.forget_master_choices(id, Some(target));
    }

    // MARK: Delete

    /// Only a session made by hand that no light is in. Flats, darks and bias assigned to it do not keep it: they leave it.
    pub fn can_delete_session(&self, id: &str) -> bool {
        if Self::is_derived(id) || !self.has_record(id) {
            return false;
        }
        let groups = self.frame_groups();
        !self.capture_scope_map().iter().any(|(url, scope)| {
            scope.contains(id)
                && matches!(
                    groups.get(url),
                    Some(FrameGroup::Lights | FrameGroup::Unsorted)
                )
        })
    }

    /// Deletes the session. It leaves every set of sessions it was in; a set that is left empty is All Sessions again.
    pub fn delete_session(&mut self, id: &str) {
        if !self.can_delete_session(id) {
            return;
        }
        self.capture_sessions.retain(|session| session.id != id);
        let urls: Vec<PathBuf> = self
            .capture_scopes
            .iter()
            .filter(|(_, scope)| scope.contains(id))
            .map(|(url, _)| url.clone())
            .collect();
        for url in urls {
            let rest = self.capture_scopes[&url].replacing(id, None);
            if rest.is_all() {
                self.capture_scopes.remove(&url);
            } else {
                self.capture_scopes.insert(url, rest);
            }
        }
        self.forget_flat_choices(id, None, |_| false);
        self.forget_master_choices(id, None);
    }

    // MARK: Lights without a flat

    /// Lets the lights of this filter in a session run without a flat, although flats of the filter exist, or goes back to the
    /// automatic choice (the flat the session's assignments give it, if any).
    pub fn set_runs_without_flat(
        &mut self,
        runs_without: bool,
        filter: Option<&str>,
        session: &str,
    ) {
        if session == CaptureScope::ALL_VALUE {
            return;
        }
        let key = FlatOverrideKey::new(session, filter);
        if runs_without {
            self.flat_overrides.insert(key);
        } else {
            self.flat_overrides.remove(&key);
        }
    }

    /// Takes the choices of a session that is gone along to `target`, or drops them; a choice for a filter the target has a flat
    /// for (`target_has_flat`, asked about the state before the merge) is dropped as well.
    fn forget_flat_choices(
        &mut self,
        id: &str,
        target: Option<&str>,
        target_has_flat: impl Fn(Option<&str>) -> bool,
    ) {
        let mut result = BTreeSet::new();
        for key in &self.flat_overrides {
            if key.session != id {
                result.insert(key.clone());
            } else if let Some(target) = target
                && !target_has_flat(key.filter.as_deref())
            {
                result.insert(FlatOverrideKey::new(target, key.filter.as_deref()));
            }
        }
        self.flat_overrides = result;
    }

    /// Takes the master choices of the slots of a session that is gone, including the slots of a set of sessions it was in: each
    /// goes to the same slot of `target` (or of the set with `target` in its place) if that has no choice yet, else (and with no
    /// target) it is dropped. Slots of other sessions and of All Sessions are not touched.
    fn forget_master_choices(&mut self, id: &str, target: Option<&str>) {
        let slots: Vec<MasterSlot> = self.master_choices.keys().cloned().collect();
        for slot in slots {
            let Some(key) = slot.session.as_deref() else {
                continue;
            };
            if !CaptureScope::ids_of_key(key).iter().any(|part| part == id) {
                continue;
            }
            let scope = CaptureScope::new(CaptureScope::ids_of_key(key).into_iter().collect());
            let Some(choice) = self.master_choices.remove(&slot) else {
                continue;
            };
            let Some(target) = target else {
                continue;
            };
            let moved_scope = scope.replacing(id, Some(target));
            let moved = MasterSlot::new(slot.kind, slot.label.as_deref(), Some(&moved_scope.key()));
            self.master_choices.entry(moved).or_insert(choice);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_is_trimmed_and_lowercased_and_empty_means_none() {
        assert_eq!(
            FlatOverrideKey::new("s", Some("  Ha ")).filter.as_deref(),
            Some("ha")
        );
        assert_eq!(FlatOverrideKey::new("s", Some("  ")).filter, None);
        assert_eq!(
            FlatOverrideKey::new("s", Some("HA")),
            FlatOverrideKey::new("s", Some("ha"))
        );
    }

    #[test]
    fn keys_sort_by_session_then_filter_with_none_first() {
        let mut keys = [
            FlatOverrideKey::new("b", None),
            FlatOverrideKey::new("a", Some("l")),
            FlatOverrideKey::new("a", None),
        ];
        keys.sort();
        assert_eq!(
            keys.iter()
                .map(|k| (k.session.as_str(), k.filter.as_deref()))
                .collect::<Vec<_>>(),
            vec![("a", None), ("a", Some("l")), ("b", None)]
        );
    }
}
