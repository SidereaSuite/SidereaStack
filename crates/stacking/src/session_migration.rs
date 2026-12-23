//! Upgrading the assignments of a manifest from before SIDEREA-105 (Swift: `SessionMigration.swift`). The format version stays 1:
//! nothing is added that an older reader would trip over, and an old file loads.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::frame_project::FrameProject;
use crate::session_editing::FlatOverrideKey;
use crate::sessions::{CaptureScope, CaptureSession};
use crate::stacking_session::FrameGroup;

impl FrameProject {
    /// Brings the assignments read from a manifest into the model of SIDEREA-105, after the frames and sessions are loaded (Swift:
    /// `migrateSessionAssignments(legacyFlatSources:zoneIsStored:)`):
    ///
    /// - A light is in exactly one session; an assignment to all sessions or to several does not count for it.
    /// - A flat, dark or bias frame is assigned only to sessions that have lights, or that the user made by hand (they have a
    ///   record and need no lights, so an assignment to one is never dropped); the derived sessions (a night, "No Date") of an
    ///   assignment that have no lights drop out, and an assignment left without any is All Sessions (a night whose lights might be
    ///   among the missing frames keeps it). A flat of another night, which used to be a session of its own, is All Sessions unless
    ///   it was assigned.
    /// - `legacy_flat_sources` are the choices "use the flat of session X for the lights of session S and this filter" of
    ///   SIDEREA-98 as `(key, X)`: the flats of that filter that were X's (assigned to it, or taken in its night) are assigned to S
    ///   as well, and stay assigned to X where X has lights, so the lights of X keep their flat. A session without lights drops out
    ///   of it as above.
    ///
    /// `zone_is_stored` is whether the manifest named the zone its nights were cut in (SIDEREA-116). One that did not (saved
    /// before) was written in a zone we do not know, which may not be the one in use: a night id that has no lights here might be a
    /// night of the lights in the other zone, so its assignment stays instead of being made final by the next save. With a stored
    /// zone the nights are the ones that were saved and the rules above apply.
    pub fn migrate_session_assignments(
        &mut self,
        legacy_flat_sources: Vec<(FlatOverrideKey, String)>,
        zone_is_stored: bool,
    ) {
        let groups = self.frame_groups();
        for (url, group) in &groups {
            if matches!(group, FrameGroup::Lights | FrameGroup::Unsorted)
                && self
                    .capture_scopes
                    .get(url)
                    .is_some_and(|scope| scope.single_session().is_none())
            {
                self.capture_scopes.remove(url);
            }
        }
        let light_ids = self.light_session_ids(&self.capture_scope_map());
        // A light whose file is missing and that was never assigned has no night we can read, so a night might have lights that we
        // do not see: until the file is back, an assignment to a night is kept rather than dropped.
        let has_unknown_lights = self
            .missing_in(FrameGroup::Lights)
            .iter()
            .any(|frame| !self.capture_scopes.contains_key(&frame.url));
        // A session made by hand is as good as its record; it is not derived from lights, so it needs none. One without a record,
        // and without lights, is not a session any more.
        let can_keep = |this: &FrameProject, id: &str| -> bool {
            let may_be_of_another_zone =
                !zone_is_stored && id.starts_with(CaptureSession::NIGHT_PREFIX);
            light_ids.contains(id)
                || if FrameProject::is_derived(id) {
                    has_unknown_lights || may_be_of_another_zone
                } else {
                    this.capture_sessions.iter().any(|session| session.id == id)
                }
        };

        // The scope of every flat before this version: what was assigned, else the night it was taken in.
        let mut before: BTreeMap<PathBuf, CaptureScope> = BTreeMap::new();
        for entry in self.entries_in(FrameGroup::Flats) {
            let scope = self
                .capture_scopes
                .get(&entry.url)
                .cloned()
                .unwrap_or_else(|| self.night_scope(entry.captured_at, entry.uses_camera_clock));
            before.insert(entry.url, scope);
        }
        for frame in self.missing_in(FrameGroup::Flats) {
            let scope = self
                .capture_scopes
                .get(&frame.url)
                .cloned()
                .unwrap_or_else(|| self.night_scope(None, false));
            before.insert(frame.url.clone(), scope);
        }

        for (url, group) in &groups {
            if !matches!(
                group,
                FrameGroup::Darks | FrameGroup::Flats | FrameGroup::Bias
            ) {
                continue;
            }
            let Some(scope) = self.capture_scopes.get(url) else {
                continue;
            };
            let kept: BTreeSet<String> = scope
                .session_ids
                .iter()
                .filter(|id| can_keep(self, id))
                .cloned()
                .collect();
            if kept.is_empty() {
                self.capture_scopes.remove(url);
            } else {
                self.capture_scopes
                    .insert(url.clone(), CaptureScope::new(kept));
            }
        }

        let mut sources = legacy_flat_sources;
        sources.sort();
        for (key, from) in sources {
            if !can_keep(self, &key.session) || from == key.session {
                continue;
            }
            // Only loaded flats say which filter they are for.
            for entry in self.entries_in(FrameGroup::Flats) {
                if FlatOverrideKey::new(key.session.clone(), entry.filter.as_deref()).filter
                    != key.filter
                {
                    continue;
                }
                let Some(was) = before.get(&entry.url) else {
                    continue;
                };
                if !was.contains(&from) {
                    continue;
                }
                let mut ids = self
                    .capture_scopes
                    .get(&entry.url)
                    .map(|scope| scope.session_ids.clone())
                    .unwrap_or_default();
                ids.extend(
                    was.session_ids
                        .iter()
                        .filter(|id| can_keep(self, id))
                        .cloned(),
                );
                ids.insert(key.session.clone());
                self.capture_scopes
                    .insert(entry.url.clone(), CaptureScope::new(ids));
            }
        }
    }
}
