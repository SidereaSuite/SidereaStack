//! Swift: the manifest parts of `CaptureSessionTests` (`CaptureSessionManifestTests`), `SessionManagementTests`
//! (`SessionManagementManifestTests`), `SessionNotesTests` (`SessionNotesManifestTests`), `SessionTimeZoneTests`
//! (`ProjectTimeZoneTests`) and `SessionSetsTests` (`SessionSetManifestTests`, the migration of SIDEREA-105).

mod common;
mod session_support;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::{FrameSpec, TempDir, add_frames, read_json, write_frame};
use serde_json::{Value, json};
use session_support::*;
use stack_core::FrameType;
use stack_stacking::time::Zone;
use stack_stacking::{
    CaptureScope, CaptureSession, FlatOverrideKey, FrameGroup, FrameProject, NoBookmarks,
    ProjectFolder,
};

fn utc() -> Zone {
    Zone::utc()
}

fn berlin() -> Zone {
    Zone::from_identifier("Europe/Berlin").expect("Berlin")
}

fn sydney() -> Zone {
    Zone::from_identifier("Australia/Sydney").expect("Sydney")
}

fn decode(text: &str, zone: &Zone) -> FrameProject {
    FrameProject::decode(text.as_bytes(), &NoBookmarks, zone).expect("a manifest")
}

fn light_spec(date_obs: &str, filter: Option<&str>) -> FrameSpec {
    let spec = FrameSpec::light().exposure(30.0).date_obs(date_obs);
    match filter {
        Some(filter) => spec.filter(filter),
        None => spec,
    }
}

fn typed(frame_type: FrameType, date_obs: &str, filter: Option<&str>) -> FrameSpec {
    let spec = FrameSpec::new(Some(frame_type))
        .exposure(30.0)
        .date_obs(date_obs);
    match filter {
        Some(filter) => spec.filter(filter),
        None => spec,
    }
}

fn write(root: &Path, name: &str, spec: &FrameSpec) -> PathBuf {
    write_frame(root, name, spec)
}

/// The `frames` entries of a written manifest by the file name of the frame.
fn stored_frames(json: &Value) -> std::collections::BTreeMap<String, Value> {
    json["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .map(|entry| {
            let path = entry["path"].as_str().expect("path");
            let name = Path::new(path)
                .file_name()
                .expect("name")
                .to_string_lossy()
                .to_string();
            (name, entry.clone())
        })
        .collect()
}

fn session(id: &str, name: Option<&str>) -> CaptureSession {
    let mut session = CaptureSession::new(id);
    session.name = name.map(str::to_string);
    session
}

// MARK: - CaptureSessionManifestTests

#[test]
fn assignments_and_sessions_round_trip_and_the_version_stays_one() {
    let root = TempDir::new();
    let first = write(
        root.path(),
        "first.fits",
        &light_spec("2026-04-20T22:00:00", None),
    );
    let second = write(
        root.path(),
        "second.fits",
        &light_spec("2026-04-21T22:00:00", None),
    );
    let third = write(
        root.path(),
        "third.fits",
        &light_spec("2026-04-22T22:00:00", None),
    );
    let dark = write(
        root.path(),
        "dark.fits",
        &typed(FrameType::Dark, "2026-04-20T23:00:00", None),
    );

    let mut project = FrameProject::new("Sessions");
    add_frames(
        &mut project.session,
        &[first.clone(), second.clone(), third.clone(), dark.clone()],
    );
    let trip = project.add_session("Trip", Some("manual-trip".to_string()));
    project.assign(&one(first.clone()), &CaptureScope::session(trip.id.clone()));
    project.assign(
        &one(dark.clone()),
        &CaptureScope::session("night-2026-04-21"),
    );

    let folder = ProjectFolder::new(root.join("P"));
    project.write(&folder, &NoBookmarks).unwrap();
    let loaded = FrameProject::open(&folder, &NoBookmarks, &utc()).unwrap();

    assert_eq!(loaded.capture_sessions, vec![trip]);
    assert_eq!(
        loaded.capture_scopes,
        [
            (first.clone(), CaptureScope::session("manual-trip")),
            (dark.clone(), CaptureScope::session("night-2026-04-21")),
        ]
        .into_iter()
        .collect()
    );
    let scopes: Vec<CaptureScope> = loaded
        .entries_in(FrameGroup::Lights)
        .iter()
        .map(|entry| loaded.scope_of(entry))
        .collect();
    assert_eq!(
        scopes,
        vec![
            CaptureScope::session("manual-trip"),
            CaptureScope::session("night-2026-04-21"),
            CaptureScope::session("night-2026-04-22"),
        ]
    );

    let json = read_json(&folder.manifest_url());
    assert_eq!(json["version"], 1);
    let sessions = json["sessions"].as_array().expect("sessions");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0]["id"], "manual-trip");
    assert_eq!(sessions[0]["name"], "Trip");
    let stored = stored_frames(&json);
    assert_eq!(stored["first.fits"]["session"], "manual-trip");
    assert_eq!(stored["dark.fits"]["session"], "night-2026-04-21");
    assert!(stored["second.fits"].get("session").is_none());
    assert!(stored["third.fits"].get("session").is_none());
}

#[test]
fn a_project_without_sessions_writes_no_session_fields() {
    let root = TempDir::new();
    let light = write(
        root.path(),
        "light.fits",
        &light_spec("2026-04-20T22:00:00", None),
    );
    let mut project = FrameProject::new("Plain");
    add_frames(&mut project.session, std::slice::from_ref(&light));

    let json: Value = serde_json::from_slice(&project.encoded(&NoBookmarks).unwrap()).unwrap();
    assert!(json.get("sessions").is_none());
    assert!(json["frames"][0].get("session").is_none());
}

#[test]
fn an_old_manifest_loads_with_the_default_sessions() {
    let root = TempDir::new();
    let light = write(
        root.path(),
        "light.fits",
        &light_spec("2026-04-21T01:00:00", None),
    );
    let dark = write(
        root.path(),
        "dark.fits",
        &typed(FrameType::Dark, "2026-04-21T01:00:00", None),
    );
    let manifest = format!(
        r#"{{"version": 1, "name": "Old", "frames": [
          {{"path": {}, "group": "lights"}}, {{"path": {}, "group": "darks"}}]}}"#,
        json!(light.to_string_lossy()),
        json!(dark.to_string_lossy())
    );
    let loaded = decode(&manifest, &utc());

    assert!(loaded.capture_sessions.is_empty() && loaded.capture_scopes.is_empty());
    let scope = |group| -> Vec<CaptureScope> {
        loaded
            .entries_in(group)
            .iter()
            .map(|entry| loaded.scope_of(entry))
            .collect()
    };
    assert_eq!(
        scope(FrameGroup::Lights),
        vec![CaptureScope::session(NIGHT_A)]
    );
    assert_eq!(scope(FrameGroup::Darks), vec![CaptureScope::all()]);
}

#[test]
fn a_missing_frame_keeps_its_session_through_saving_and_coming_back() {
    let root = TempDir::new();
    let light = write(
        root.path(),
        "light.fits",
        &light_spec("2026-04-20T22:00:00", None),
    );
    let mut project = FrameProject::new("Gone");
    add_frames(&mut project.session, std::slice::from_ref(&light));
    project.assign(&one(light.clone()), &CaptureScope::session("manual-x"));
    let folder = ProjectFolder::new(root.join("G"));
    project.write(&folder, &NoBookmarks).unwrap();
    let hidden = root.join("hidden.fits");
    std::fs::rename(&light, &hidden).unwrap();

    let loaded = FrameProject::open(&folder, &NoBookmarks, &utc()).unwrap();
    assert_eq!(
        loaded
            .missing
            .iter()
            .map(|frame| frame.url.clone())
            .collect::<Vec<_>>(),
        vec![light.clone()]
    );
    assert_eq!(
        loaded.scope_of_url(&light),
        Some(CaptureScope::session("manual-x"))
    );
    loaded.write(&folder, &NoBookmarks).unwrap();
    std::fs::rename(&hidden, &light).unwrap();

    let restored = FrameProject::open(&folder, &NoBookmarks, &utc()).unwrap();
    assert_eq!(
        restored.scope_of_url(&light),
        Some(CaptureScope::session("manual-x"))
    );
}

#[test]
fn a_session_nobody_knows_is_still_usable() {
    let manifest = r#"{"version": 1, "name": "Odd", "frames": [], "sessions": [{"id": "manual-1", "name": "Trip"}, {"id": "night-2026-04-20", "night": "2026-04-20"}]}"#;
    let loaded = decode(manifest, &utc());
    assert_eq!(
        loaded
            .capture_sessions
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        vec!["manual-1", "night-2026-04-20"]
    );
    assert_eq!(
        loaded.capture_sessions[1].night.as_deref(),
        Some("2026-04-20")
    );
    assert_eq!(loaded.capture_sessions[1].name, None);
}

// MARK: - SessionManagementManifestTests

#[test]
fn renamed_excluded_and_chosen_round_trip_and_the_version_stays_one() {
    let root = TempDir::new();
    let light_a = write(
        root.path(),
        "a.fits",
        &light_spec("2026-04-20T22:00:00", Some("CL")),
    );
    let light_b = write(
        root.path(),
        "b.fits",
        &light_spec("2026-04-21T22:00:00", Some("CL")),
    );
    let flat_b = write(
        root.path(),
        "fb.fits",
        &typed(FrameType::Flat, "2026-04-21T18:00:00", Some("CL")),
    );
    let mut project = FrameProject::new("Sessions");
    add_frames(&mut project.session, &[light_a, light_b, flat_b]);
    project.rename_session(NIGHT_A, Some("Dark site"));
    project.set_session_excluded(NIGHT_B, true);
    project.set_runs_without_flat(true, Some("CL"), NIGHT_A);
    project.set_runs_without_flat(true, None, NIGHT_B);

    let folder = ProjectFolder::new(root.join("P"));
    project.write(&folder, &NoBookmarks).unwrap();
    let loaded = FrameProject::open(&folder, &NoBookmarks, &utc()).unwrap();

    assert_eq!(loaded.capture_sessions, project.capture_sessions);
    assert_eq!(
        loaded.title_of(&CaptureScope::session(NIGHT_A)),
        "Dark site"
    );
    assert!(loaded.is_session_excluded(NIGHT_B));
    assert_eq!(
        loaded.flat_overrides,
        BTreeSet::from([
            FlatOverrideKey::new(NIGHT_A, Some("cl")),
            FlatOverrideKey::new(NIGHT_B, None)
        ])
    );

    let json = read_json(&folder.manifest_url());
    assert_eq!(json["version"], 1);
    let sessions = json["sessions"].as_array().expect("sessions");
    let by_id = |id: &str| {
        sessions
            .iter()
            .find(|s| s["id"] == id)
            .expect("session")
            .clone()
    };
    assert_eq!(by_id(NIGHT_A)["name"], "Dark site");
    assert!(by_id(NIGHT_A).get("excluded").is_none());
    assert_eq!(by_id(NIGHT_B)["excluded"], true);
    let overrides = json["flatOverrides"].as_array().expect("overrides");
    assert_eq!(overrides.len(), 2);
    let sources: BTreeSet<&str> = overrides
        .iter()
        .filter_map(|o| o["source"].as_str())
        .collect();
    assert_eq!(sources, BTreeSet::from(["none"]));
}

#[test]
fn nothing_is_written_while_nothing_is_used() {
    let mut sample = project(vec![(
        frame(
            "a",
            FrameType::Light,
            None,
            Some(60.0),
            Some("2026-04-20T22:00:00"),
        ),
        FrameGroup::Lights,
    )]);
    sample.rename_session(NIGHT_A, Some("x"));
    assert_eq!(sample.capture_sessions.len(), 1);
    sample.rename_session(NIGHT_A, None);
    let json: Value = serde_json::from_slice(&sample.encoded(&NoBookmarks).unwrap()).unwrap();
    assert!(json.get("sessions").is_none() && json.get("flatOverrides").is_none());
}

#[test]
fn an_old_manifest_loads_without_exclusions_or_choices() {
    let manifest = r#"{"version": 1, "name": "Old", "frames": [], "sessions": [{"id": "manual-1", "name": "Trip"}]}"#;
    let loaded = decode(manifest, &utc());
    assert_eq!(
        loaded.capture_sessions,
        vec![session("manual-1", Some("Trip"))]
    );
    assert!(!loaded.is_session_excluded("manual-1") && loaded.flat_overrides.is_empty());
}

#[test]
fn a_choice_of_an_unknown_session_loads_and_changes_nothing() {
    let manifest = r#"{"version": 1, "name": "Stale", "frames": [],
         "flatOverrides": [{"session": "night-2020-01-01", "filter": "CL", "source": "night-2020-01-02"},
                           {"session": "night-2020-01-01", "source": "none"}]}"#;
    let loaded = decode(manifest, &utc());
    // The flat of another session is gone from the model (it has no lights to take it for); "none" stays.
    assert_eq!(
        loaded.flat_overrides,
        BTreeSet::from([FlatOverrideKey::new("night-2020-01-01", None)])
    );
    assert!(loaded.stacked_session().session_map.without_flat.is_empty());
}

// MARK: - SessionNotesManifestTests

#[test]
fn a_note_round_trips_and_the_version_stays_one() {
    let mut sample = project(vec![
        (
            frame(
                "la",
                FrameType::Light,
                Some("CL"),
                Some(60.0),
                Some("2026-04-20T22:00:00"),
            ),
            FrameGroup::Lights,
        ),
        (
            frame(
                "lb",
                FrameType::Light,
                Some("CL"),
                Some(60.0),
                Some("2026-04-21T22:00:00"),
            ),
            FrameGroup::Lights,
        ),
    ]);
    sample.add_session("Trip", Some("manual-trip".to_string()));
    sample.set_session_notes("manual-trip", Some("Borrowed lens"));
    sample.set_session_notes(NIGHT_A, Some("Haze after 02:00"));
    sample.rename_session(NIGHT_A, Some("Garden"));

    let data = sample.encoded(&NoBookmarks).unwrap();
    let json: Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(json["version"], 1);
    let stored: std::collections::BTreeMap<String, Option<String>> = json["sessions"]
        .as_array()
        .expect("sessions")
        .iter()
        .map(|s| {
            (
                s["id"].as_str().expect("id").to_string(),
                s["notes"].as_str().map(str::to_string),
            )
        })
        .collect();
    assert_eq!(
        stored,
        [
            ("manual-trip".to_string(), Some("Borrowed lens".to_string())),
            (NIGHT_A.to_string(), Some("Haze after 02:00".to_string())),
        ]
        .into_iter()
        .collect()
    );

    let loaded = FrameProject::decode(&data, &NoBookmarks, &utc()).unwrap();
    assert_eq!(loaded.capture_sessions, sample.capture_sessions);
    assert_eq!(loaded.session_notes(NIGHT_A), "Haze after 02:00");
    assert_eq!(loaded.session_notes("manual-trip"), "Borrowed lens");
}

#[test]
fn an_empty_note_is_neither_written_nor_read() {
    let mut sample = FrameProject::new("Empty");
    let mut record = session("manual-a", Some("A"));
    record.notes = Some(String::new());
    sample.capture_sessions = vec![record];
    let json: Value = serde_json::from_slice(&sample.encoded(&NoBookmarks).unwrap()).unwrap();
    assert!(json["sessions"][0].get("notes").is_none());

    let manifest = r#"{"version": 1, "name": "E", "frames": [], "sessions": [{"id": "manual-a", "name": "A", "notes": ""}]}"#;
    assert_eq!(decode(manifest, &utc()).capture_sessions[0].notes, None);
}

#[test]
fn an_older_manifest_without_notes_loads_with_none() {
    let manifest = r#"{"version": 1, "name": "Old", "frames": [], "sessions": [{"id": "manual-a", "name": "A", "excluded": true}]}"#;
    let loaded = decode(manifest, &utc());
    let mut expected = session("manual-a", Some("A"));
    expected.is_excluded = true;
    assert_eq!(loaded.capture_sessions, vec![expected]);
    assert!(loaded.session_notes("manual-a").is_empty());
}

#[test]
fn a_session_with_only_a_note_keeps_the_assignments_of_its_calibration_frames_on_loading() {
    let flat = frame(
        "f0",
        FrameType::Flat,
        Some("CL"),
        Some(60.0),
        Some("2026-04-20T18:00:00"),
    );
    let flat_url = flat.url.clone();
    let mut sample = project(vec![
        (
            frame(
                "la",
                FrameType::Light,
                Some("CL"),
                Some(60.0),
                Some("2026-04-20T22:00:00"),
            ),
            FrameGroup::Lights,
        ),
        (flat, FrameGroup::Flats),
    ]);
    let mut only_a_note = CaptureSession::new("manual-x");
    only_a_note.notes = Some("Kept for the second rig".into());
    sample.capture_sessions = vec![only_a_note];
    sample
        .capture_scopes
        .insert(flat_url.clone(), CaptureScope::session("manual-x"));
    sample.migrate_session_assignments(Vec::new(), true);
    assert_eq!(
        sample.capture_scopes.get(&flat_url),
        Some(&CaptureScope::session("manual-x"))
    );

    // Without the record the session is not one any more and the assignment goes.
    sample.capture_sessions.clear();
    sample.migrate_session_assignments(Vec::new(), true);
    assert_eq!(sample.capture_scopes.get(&flat_url), None);
}

// MARK: - ProjectTimeZoneTests

struct Remote {
    project: FrameProject,
    dark: PathBuf,
    flat: PathBuf,
}

/// Three lights (DATE-OBS is UTC): Berlin puts the first in night A and the other two in night B, Sydney three nights.
fn berlin_project(root: &Path) -> Remote {
    let light_a = write(
        root,
        "la.fits",
        &light_spec("2026-04-20T20:00:00", Some("CL")),
    );
    let light_b = write(
        root,
        "lb.fits",
        &light_spec("2026-04-21T20:00:00", Some("CL")),
    );
    let light_c = write(
        root,
        "lc.fits",
        &light_spec("2026-04-22T03:00:00", Some("CL")),
    );
    let dark = write(
        root,
        "d.fits",
        &typed(FrameType::Dark, "2026-04-19T10:00:00", None),
    );
    let flat = write(
        root,
        "f.fits",
        &typed(FrameType::Flat, "2026-04-21T16:00:00", Some("CL")),
    );
    let mut project = FrameProject::new("Remote");
    project.time_zone = berlin();
    add_frames(
        &mut project.session,
        &[light_a, light_b, light_c, dark.clone(), flat.clone()],
    );
    project.rename_session(NIGHT_B, Some("Second night"));
    project.set_session_excluded(NIGHT_A, true);
    project.assign(&one(dark.clone()), &CaptureScope::session(NIGHT_A));
    project.assign(&one(flat.clone()), &CaptureScope::session(NIGHT_B));
    Remote {
        project,
        dark,
        flat,
    }
}

fn lights_stacked(project: &FrameProject) -> Vec<String> {
    project.stacked_session()[FrameGroup::Lights]
        .iter()
        .map(|frame| {
            frame
                .url
                .file_name()
                .expect("name")
                .to_string_lossy()
                .to_string()
        })
        .collect()
}

#[test]
fn a_project_saved_in_berlin_keeps_its_nights_on_a_mac_in_sydney() {
    let root = TempDir::new();
    let Remote {
        project,
        dark,
        flat,
    } = berlin_project(root.path());
    assert_eq!(ids_of(&project), vec![NIGHT_A, NIGHT_B]);

    let folder = ProjectFolder::new(root.join("P"));
    project.write(&folder, &NoBookmarks).unwrap();
    let loaded = FrameProject::open(&folder, &NoBookmarks, &sydney()).unwrap();

    assert_eq!(loaded.time_zone.identifier(), "Europe/Berlin");
    assert_eq!(ids_of(&loaded), vec![NIGHT_A, NIGHT_B]);
    assert_eq!(
        loaded.scope_of_url(&dark),
        Some(CaptureScope::session(NIGHT_A))
    );
    assert_eq!(
        loaded.scope_of_url(&flat),
        Some(CaptureScope::session(NIGHT_B))
    );
    assert_eq!(
        loaded.title_of(&CaptureScope::session(NIGHT_B)),
        "Second night"
    );
    assert!(
        loaded
            .capture_sessions
            .iter()
            .find(|s| s.id == NIGHT_A)
            .is_some_and(|s| s.is_excluded)
    );
    assert_eq!(loaded.capture_sessions, project.capture_sessions);
    // The excluded night is still left out of the stack.
    assert_eq!(lights_stacked(&loaded), vec!["lb.fits", "lc.fits"]);
}

#[test]
fn changing_the_project_zone_moves_frames_into_the_new_nights_and_keeps_everything_keyed_by_night_id()
 {
    let root = TempDir::new();
    let Remote {
        mut project,
        dark,
        flat,
    } = berlin_project(root.path());
    assert_eq!(ids_of(&project), vec![NIGHT_A, NIGHT_B]);
    let sessions_before = project.capture_sessions.clone();

    // What the app's `setTimeZone` does: only the zone changes.
    project.time_zone = sydney();

    // Sydney puts the three lights into three nights.
    assert_eq!(ids_of(&project), vec![NIGHT_A, NIGHT_B, NIGHT_C]);
    // Name and exclusion stay with the night ids they were made for, and so do the assignments.
    assert_eq!(project.capture_sessions, sessions_before);
    assert_eq!(
        project.session_name(NIGHT_B).as_deref(),
        Some("Second night")
    );
    assert!(project.is_session_excluded(NIGHT_A));
    assert_eq!(
        project.title_of(&CaptureScope::session(NIGHT_B)),
        "Second night"
    );
    assert_eq!(
        project.scope_of_url(&dark),
        Some(CaptureScope::session(NIGHT_A))
    );
    assert_eq!(
        project.scope_of_url(&flat),
        Some(CaptureScope::session(NIGHT_B))
    );
    // The stack reads the new zone, and the excluded night is still left out.
    assert_eq!(
        project.stacked_session().time_zone.identifier(),
        "Australia/Sydney"
    );
    assert_eq!(lights_stacked(&project), vec!["lb.fits", "lc.fits"]);
}

#[test]
fn the_zone_round_trips_through_the_manifest_and_the_version_stays_one() {
    let mut project = FrameProject::new("Zone");
    project.time_zone = berlin();
    let data = project.encoded(&NoBookmarks).unwrap();
    let written: Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(written["timeZone"], "Europe/Berlin");
    assert_eq!(written["version"], 1);
    let loaded = FrameProject::decode(&data, &NoBookmarks, &sydney()).unwrap();
    assert_eq!(loaded.time_zone, berlin());
}

#[test]
fn a_manifest_without_a_zone_uses_the_one_the_caller_passes() {
    let manifest = r#"{"version": 1, "name": "Old", "frames": []}"#;
    assert_eq!(decode(manifest, &sydney()).time_zone, sydney());
    assert_eq!(decode(manifest, &berlin()).time_zone, berlin());
}

#[test]
fn an_invalid_zone_falls_back_to_the_one_the_caller_passes() {
    for value in ["Mars/Olympus_Mons", ""] {
        let manifest =
            format!(r#"{{"version": 1, "name": "Odd", "timeZone": "{value}", "frames": []}}"#);
        assert_eq!(decode(&manifest, &sydney()).time_zone, sydney());
    }
}

#[test]
fn a_stored_zone_keeps_the_old_rule_that_drops_an_assignment_to_a_night_without_lights() {
    let root = TempDir::new();
    let light = write(
        root.path(),
        "l.fits",
        &light_spec("2026-04-20T20:00:00", Some("CL")),
    );
    let flat = write(
        root.path(),
        "f.fits",
        &typed(FrameType::Flat, "2026-04-20T10:00:00", Some("CL")),
    );
    let manifest = |zone: Option<&str>| {
        let field = zone.map_or(String::new(), |zone| format!(r#""timeZone": "{zone}", "#));
        format!(
            r#"{{"version": 1, {field}"name": "M", "frames": [
              {{"path": {}, "group": "lights"}}, {{"path": {}, "group": "flats", "session": "{NIGHT_C}"}}]}}"#,
            json!(light.to_string_lossy()),
            json!(flat.to_string_lossy())
        )
    };

    // The zone is known: night C has no lights, so the flat is for All Sessions, as before.
    let known = decode(&manifest(Some("UTC")), &sydney());
    assert_eq!(known.scope_of_url(&flat), Some(CaptureScope::all()));
    // The zone is not: night C may be a night of the zone it was saved in, so the assignment is not thrown away on loading.
    let unknown = decode(&manifest(None), &sydney());
    assert_eq!(
        unknown.scope_of_url(&flat),
        Some(CaptureScope::session(NIGHT_C))
    );
}

// MARK: - SessionSetManifestTests

fn write_set_frame(
    root: &Path,
    name: &str,
    frame_type: FrameType,
    date_obs: &str,
    filter: Option<&str>,
) -> PathBuf {
    write(root, name, &typed(frame_type, date_obs, filter))
}

#[test]
fn a_set_is_stored_as_a_list_and_one_session_or_all_as_before() {
    let root = TempDir::new();
    let light_a = write_set_frame(
        root.path(),
        "la.fits",
        FrameType::Light,
        "2026-04-20T22:00:00",
        Some("CL"),
    );
    let light_b = write_set_frame(
        root.path(),
        "lb.fits",
        FrameType::Light,
        "2026-04-21T22:00:00",
        Some("CL"),
    );
    let light_c = write_set_frame(
        root.path(),
        "lc.fits",
        FrameType::Light,
        "2026-04-22T22:00:00",
        Some("CL"),
    );
    let flat_ab = write_set_frame(
        root.path(),
        "fab.fits",
        FrameType::Flat,
        "2026-04-20T18:00:00",
        Some("CL"),
    );
    let flat_c = write_set_frame(
        root.path(),
        "fc.fits",
        FrameType::Flat,
        "2026-04-22T18:00:00",
        Some("CL"),
    );
    let dark = write_set_frame(
        root.path(),
        "d.fits",
        FrameType::Dark,
        "2026-04-19T10:00:00",
        None,
    );
    let mut project = FrameProject::new("Sets");
    add_frames(
        &mut project.session,
        &[
            light_a,
            light_b,
            light_c,
            flat_ab.clone(),
            flat_c.clone(),
            dark.clone(),
        ],
    );
    project.assign(&one(flat_ab.clone()), &set_of(&[NIGHT_B, NIGHT_A]));
    project.assign(&one(flat_c.clone()), &CaptureScope::session(NIGHT_C));

    let folder = ProjectFolder::new(root.join("P"));
    project.write(&folder, &NoBookmarks).unwrap();
    let manifest = read_json(&folder.manifest_url());
    let stored = stored_frames(&manifest);
    assert_eq!(manifest["version"], 1);
    assert_eq!(stored["fab.fits"]["sessions"], json!([NIGHT_A, NIGHT_B]));
    assert!(stored["fab.fits"].get("session").is_none());
    assert_eq!(stored["fc.fits"]["session"], NIGHT_C);
    assert!(stored["fc.fits"].get("sessions").is_none());
    assert!(
        stored["d.fits"].get("session").is_none() && stored["d.fits"].get("sessions").is_none()
    );
    assert!(stored["la.fits"].get("session").is_none());

    let loaded = FrameProject::open(&folder, &NoBookmarks, &utc()).unwrap();
    assert_eq!(loaded.capture_scopes, project.capture_scopes);
    assert_eq!(
        loaded.scope_of_url(&flat_ab),
        Some(set_of(&[NIGHT_A, NIGHT_B]))
    );
    assert_eq!(
        loaded.scope_of_url(&flat_c),
        Some(CaptureScope::session(NIGHT_C))
    );
    assert_eq!(loaded.scope_of_url(&dark), Some(CaptureScope::all()));
}

/// A manifest as the version of SIDEREA-98 wrote it: flats default to the session of their night, one flat was taken from a session
/// for lights that had none, and assignments name sessions that have lights or not.
fn old_project(root: &Path) -> (String, std::collections::BTreeMap<&'static str, PathBuf>) {
    let mut urls = std::collections::BTreeMap::new();
    let mut add =
        |name: &'static str, frame_type: FrameType, date_obs: &str, filter: Option<&str>| {
            urls.insert(
                name,
                write_set_frame(root, &format!("{name}.fits"), frame_type, date_obs, filter),
            );
        };
    add("la", FrameType::Light, "2026-04-20T22:00:00", Some("CL"));
    add("lb", FrameType::Light, "2026-04-21T22:00:00", Some("CL"));
    add("lx", FrameType::Light, "2026-04-22T22:00:00", Some("CL"));
    add("fa", FrameType::Flat, "2026-04-20T18:00:00", Some("CL"));
    add("fb", FrameType::Flat, "2026-04-21T18:00:00", Some("CL"));
    add("fc", FrameType::Flat, "2026-04-25T18:00:00", Some("CL"));
    add("fd", FrameType::Flat, "2026-04-26T18:00:00", Some("CL"));
    add("fe", FrameType::Flat, "2026-04-27T18:00:00", Some("CL"));
    add("dd", FrameType::Dark, "2026-04-19T10:00:00", None);
    add("de", FrameType::Dark, "2026-04-19T10:01:00", None);
    let entry = |name: &str, group: &str, session: Option<&str>| -> String {
        let session = session.map_or(String::new(), |s| format!(r#", "session": "{s}""#));
        format!(
            r#"{{"path": {}, "group": "{group}"{session}}}"#,
            json!(urls[name].to_string_lossy())
        )
    };
    let manifest = format!(
        r#"{{"version": 1, "timeZone": "UTC", "name": "Old", "frames": [
          {}, {}, {},
          {}, {}, {},
          {}, {},
          {}, {}],
         "sessions": [{{"id": "night-2026-04-20", "night": "2026-04-20", "name": "Dark site"}}, {{"id": "manual-flats", "name": "Flat day"}}],
         "flatOverrides": [
           {{"session": "night-2026-04-21", "filter": "CL", "source": "night-2026-04-25"}},
           {{"session": "night-2026-04-20", "filter": "CL", "source": "night-2026-04-21"}},
           {{"session": "night-2026-04-22", "source": "none"}}]}}"#,
        entry("la", "lights", None),
        entry("lb", "lights", None),
        entry("lx", "lights", Some("all")),
        entry("fa", "flats", None),
        entry("fb", "flats", None),
        entry("fc", "flats", None),
        entry("fd", "flats", Some("night-2026-05-01")),
        entry("fe", "flats", Some("night-2026-04-20")),
        entry("dd", "darks", Some("night-2026-04-21")),
        entry("de", "darks", Some("night-2026-06-01")),
    );
    (manifest, urls)
}

#[test]
fn an_old_manifest_moves_to_sessions_from_lights() {
    let root = TempDir::new();
    let (manifest, urls) = old_project(root.path());
    let loaded = decode(&manifest, &utc());

    let scope = |name: &str| loaded.scope_of_url(&urls[name]);
    // A light is in one session: the "all" of a light does not count, it follows its night.
    assert_eq!(scope("lx"), Some(CaptureScope::session(NIGHT_C)));
    assert!(!loaded.capture_scopes.contains_key(&urls["lx"]));
    // A flat that followed its night is All Sessions now ...
    assert_eq!(scope("fa"), Some(CaptureScope::all()));
    // ... unless a choice used it: the flat of night B was taken for the lights of night A, so it is for both nights now.
    assert_eq!(scope("fb"), Some(set_of(&[NIGHT_A, NIGHT_B])));
    // The flat of a night without lights that night B's lights took is assigned to B alone.
    assert_eq!(scope("fc"), Some(CaptureScope::session(NIGHT_B)));
    // An assignment to a session without lights is All Sessions; one to a session with lights stays.
    assert_eq!(scope("fd"), Some(CaptureScope::all()));
    assert_eq!(scope("fe"), Some(CaptureScope::session(NIGHT_A)));
    assert_eq!(scope("dd"), Some(CaptureScope::session(NIGHT_B)));
    assert_eq!(scope("de"), Some(CaptureScope::all()));
    // The choice to run without a flat stays, the one for a flat of another session is gone.
    assert_eq!(
        loaded.flat_overrides,
        BTreeSet::from([FlatOverrideKey::new(NIGHT_C, None)])
    );
    // The record of the renamed night stays, and so does a session made by hand that has no lights now.
    assert_eq!(
        loaded
            .capture_sessions
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        vec![NIGHT_A, "manual-flats"]
    );
    assert_eq!(
        ids_of(&loaded),
        vec![NIGHT_A, NIGHT_B, NIGHT_C, "manual-flats"]
    );
    assert_eq!(
        loaded.title_of(&CaptureScope::session(NIGHT_A)),
        "Dark site"
    );
}

#[test]
fn the_migrated_project_is_written_in_the_new_form_and_loading_that_changes_nothing() {
    let root = TempDir::new();
    let (manifest, _) = old_project(root.path());
    let loaded = decode(&manifest, &utc());

    // Saved again, the manifest says no more than the new model can hold, and loading it changes nothing.
    let data = loaded.encoded(&NoBookmarks).unwrap();
    let written: Value = serde_json::from_slice(&data).unwrap();
    let sources: Vec<&str> = written["flatOverrides"]
        .as_array()
        .expect("overrides")
        .iter()
        .filter_map(|o| o["source"].as_str())
        .collect();
    assert_eq!(sources, vec!["none"]);
    let stored = stored_frames(&written);
    assert_eq!(stored["fb.fits"]["sessions"], json!([NIGHT_A, NIGHT_B]));
    assert_eq!(stored["fc.fits"]["session"], NIGHT_B);
    assert!(
        stored["fa.fits"].get("session").is_none() && stored["fd.fits"].get("session").is_none()
    );
    assert!(stored["lx.fits"].get("session").is_none());
    assert_eq!(written["version"], 1);
    let again = FrameProject::decode(&data, &NoBookmarks, &utc()).unwrap();
    assert_eq!(again.capture_scopes, loaded.capture_scopes);
    assert_eq!(again.capture_sessions, loaded.capture_sessions);
    assert_eq!(again.flat_overrides, loaded.flat_overrides);
}

#[test]
fn an_assignment_to_a_night_is_kept_while_its_lights_might_be_among_the_missing_frames() {
    let root = TempDir::new();
    let flat = write_set_frame(
        root.path(),
        "f.fits",
        FrameType::Flat,
        "2026-04-20T18:00:00",
        Some("CL"),
    );
    let gone = root.join("gone.fits");
    let manifest = |light_exists: bool| {
        if light_exists {
            write_set_frame(
                root.path(),
                "gone.fits",
                FrameType::Light,
                "2026-04-21T22:00:00",
                Some("CL"),
            );
        }
        format!(
            r#"{{"version": 1, "timeZone": "UTC", "name": "M", "frames": [
              {{"path": {}, "group": "lights"}}, {{"path": {}, "group": "flats", "session": "{NIGHT_A}"}}]}}"#,
            json!(gone.to_string_lossy()),
            json!(flat.to_string_lossy())
        )
    };

    // The light's file is not there, so its night is unknown: the flat keeps its assignment.
    let unknown = decode(&manifest(false), &utc());
    assert_eq!(
        unknown
            .missing
            .iter()
            .map(|frame| frame.url.clone())
            .collect::<Vec<_>>(),
        vec![gone.clone()]
    );
    assert_eq!(
        unknown.scope_of_url(&flat),
        Some(CaptureScope::session(NIGHT_A))
    );
    // With the light there and in another night, night A has no lights: All Sessions.
    let known = decode(&manifest(true), &utc());
    assert!(known.missing.is_empty());
    assert_eq!(known.scope_of_url(&flat), Some(CaptureScope::all()));
}

#[test]
fn a_new_manifest_with_a_set_of_a_session_that_has_no_lights_keeps_only_the_ones_that_do() {
    let root = TempDir::new();
    let light = write_set_frame(
        root.path(),
        "l.fits",
        FrameType::Light,
        "2026-04-20T22:00:00",
        Some("CL"),
    );
    let flat = write_set_frame(
        root.path(),
        "f.fits",
        FrameType::Flat,
        "2026-04-20T18:00:00",
        Some("CL"),
    );
    let manifest = format!(
        r#"{{"version": 1, "timeZone": "UTC", "name": "M", "frames": [
          {{"path": {}, "group": "lights"}},
          {{"path": {}, "group": "flats", "sessions": ["night-2026-04-20", "night-2026-04-23"]}}]}}"#,
        json!(light.to_string_lossy()),
        json!(flat.to_string_lossy())
    );
    let loaded = decode(&manifest, &utc());
    assert_eq!(
        loaded.scope_of_url(&flat),
        Some(CaptureScope::session(NIGHT_A))
    );
}

#[test]
fn an_assignment_to_an_empty_hand_made_session_survives_saving_and_loading() {
    let root = TempDir::new();
    let light = write_set_frame(
        root.path(),
        "l.fits",
        FrameType::Light,
        "2026-04-20T22:00:00",
        Some("CL"),
    );
    let flat = write_set_frame(
        root.path(),
        "f.fits",
        FrameType::Flat,
        "2026-04-20T18:00:00",
        Some("CL"),
    );
    let dark_frame = write_set_frame(
        root.path(),
        "d.fits",
        FrameType::Dark,
        "2026-04-19T10:00:00",
        None,
    );
    let bias = write(
        root.path(),
        "b.fits",
        &FrameSpec::bias()
            .exposure(0.0)
            .date_obs("2026-04-19T10:30:00"),
    );
    let mut project = FrameProject::new("Sets");
    add_frames(
        &mut project.session,
        &[light, flat.clone(), dark_frame.clone(), bias.clone()],
    );
    let trip = project.add_session("Trip", Some("manual-trip".to_string()));
    // The flat is for the empty session alone, the dark for it and for the night of the lights, the bias for the empty session too.
    project.assign(&one(flat.clone()), &CaptureScope::session(trip.id.clone()));
    project.assign(&one(dark_frame.clone()), &set_of(&[NIGHT_A, &trip.id]));
    project.assign(&one(bias.clone()), &CaptureScope::session(trip.id.clone()));
    assert_eq!(
        project.scope_of_url(&flat),
        Some(CaptureScope::session(trip.id.clone()))
    );

    let folder = ProjectFolder::new(root.join("P"));
    project.write(&folder, &NoBookmarks).unwrap();
    let loaded = FrameProject::open(&folder, &NoBookmarks, &utc()).unwrap();

    assert_eq!(
        loaded.scope_of_url(&flat),
        Some(CaptureScope::session(trip.id.clone()))
    );
    assert_eq!(
        loaded.scope_of_url(&dark_frame),
        Some(set_of(&[NIGHT_A, &trip.id]))
    );
    assert_eq!(
        loaded.scope_of_url(&bias),
        Some(CaptureScope::session(trip.id.clone()))
    );
    assert_eq!(loaded.capture_scopes, project.capture_scopes);
    assert_eq!(loaded.capture_sessions, project.capture_sessions);
    // And saving the loaded project writes the same manifest.
    assert_eq!(
        loaded.encoded(&NoBookmarks).unwrap(),
        project.encoded(&NoBookmarks).unwrap()
    );
}

#[test]
fn an_assignment_to_a_hand_made_session_without_a_record_is_dropped_like_one_to_a_night_without_lights()
 {
    let root = TempDir::new();
    let light = write_set_frame(
        root.path(),
        "l.fits",
        FrameType::Light,
        "2026-04-20T22:00:00",
        Some("CL"),
    );
    let flat = write_set_frame(
        root.path(),
        "f.fits",
        FrameType::Flat,
        "2026-04-20T18:00:00",
        Some("CL"),
    );
    let manifest = format!(
        r#"{{"version": 1, "name": "M", "frames": [
          {{"path": {}, "group": "lights"}},
          {{"path": {}, "group": "flats", "sessions": ["manual-gone", "manual-trip"]}}],
         "sessions": [{{"id": "manual-trip", "name": "Trip"}}]}}"#,
        json!(light.to_string_lossy()),
        json!(flat.to_string_lossy())
    );
    let loaded = decode(&manifest, &utc());
    // The session that has a record keeps the flat, the one that has none (it would show as its raw id) does not.
    assert_eq!(
        loaded.scope_of_url(&flat),
        Some(CaptureScope::session("manual-trip"))
    );
}

#[test]
fn a_light_assigned_to_all_or_to_a_set_in_a_manifest_follows_its_night() {
    let root = TempDir::new();
    let light = write_set_frame(
        root.path(),
        "l.fits",
        FrameType::Light,
        "2026-04-20T22:00:00",
        Some("CL"),
    );
    let manifest = format!(
        r#"{{"version": 1, "timeZone": "UTC", "name": "M", "frames": [
          {{"path": {}, "group": "lights", "sessions": ["night-2026-04-20", "night-2026-04-21"]}}]}}"#,
        json!(light.to_string_lossy()),
    );
    let loaded = decode(&manifest, &utc());
    assert!(loaded.capture_scopes.is_empty());
    assert_eq!(
        loaded.scope_of_url(&light),
        Some(CaptureScope::session(NIGHT_A))
    );
}

#[test]
fn an_unsorted_frame_assigned_to_a_set_in_a_manifest_follows_its_night() {
    let root = TempDir::new();
    let unsorted = write_set_frame(
        root.path(),
        "u.fits",
        FrameType::Light,
        "2026-04-20T22:00:00",
        Some("CL"),
    );
    let manifest = format!(
        r#"{{"version": 1, "timeZone": "UTC", "name": "M", "frames": [
          {{"path": {}, "group": "unsorted", "sessions": ["night-2026-04-20", "night-2026-04-21"]}}]}}"#,
        json!(unsorted.to_string_lossy()),
    );
    let loaded = decode(&manifest, &utc());
    // Like a light, an unsorted frame is in exactly one session, so the set is dropped on loading.
    assert!(loaded.capture_scopes.is_empty());
    assert_eq!(
        loaded.scope_of_url(&unsorted),
        Some(CaptureScope::session(NIGHT_A))
    );
}

#[test]
fn an_unsorted_frame_keeps_its_assignment_to_a_session_that_has_no_record_while_a_flat_loses_it() {
    // Only the calibration frames are checked against the sessions that exist (Swift: `where group == .darks || .flats || .bias`):
    // the sessions an unsorted frame names are not lights' sessions, so none of them counts as made by hand without a record.
    let root = TempDir::new();
    let unsorted = write_set_frame(
        root.path(),
        "u.fits",
        FrameType::Light,
        "2026-04-20T22:00:00",
        Some("CL"),
    );
    let flat = write_set_frame(
        root.path(),
        "f.fits",
        FrameType::Flat,
        "2026-04-20T18:00:00",
        Some("CL"),
    );
    let manifest = format!(
        r#"{{"version": 1, "timeZone": "UTC", "name": "M", "frames": [
          {{"path": {}, "group": "unsorted", "sessions": ["manual-gone"]}},
          {{"path": {}, "group": "flats", "sessions": ["manual-gone"]}}]}}"#,
        json!(unsorted.to_string_lossy()),
        json!(flat.to_string_lossy()),
    );
    let loaded = decode(&manifest, &utc());
    assert_eq!(
        loaded.scope_of_url(&unsorted),
        Some(CaptureScope::session("manual-gone"))
    );
    assert_eq!(loaded.scope_of_url(&flat), Some(CaptureScope::all()));
}

#[test]
fn a_legacy_flat_choice_for_a_session_without_lights_or_for_itself_changes_nothing() {
    let root = TempDir::new();
    let light = write_set_frame(
        root.path(),
        "l.fits",
        FrameType::Light,
        "2026-04-20T22:00:00",
        Some("CL"),
    );
    let flat_a = write_set_frame(
        root.path(),
        "fa.fits",
        FrameType::Flat,
        "2026-04-20T18:00:00",
        Some("CL"),
    );
    let flat_b = write_set_frame(
        root.path(),
        "fb.fits",
        FrameType::Flat,
        "2026-04-21T18:00:00",
        Some("CL"),
    );
    let manifest = format!(
        r#"{{"version": 1, "timeZone": "UTC", "name": "M", "frames": [
          {{"path": {}, "group": "lights"}}, {{"path": {}, "group": "flats"}}, {{"path": {}, "group": "flats"}}],
         "flatOverrides": [
           {{"session": "night-2026-04-22", "filter": "CL", "source": "night-2026-04-21"}},
           {{"session": "{NIGHT_A}", "filter": "CL", "source": "{NIGHT_A}"}}]}}"#,
        json!(light.to_string_lossy()),
        json!(flat_a.to_string_lossy()),
        json!(flat_b.to_string_lossy()),
    );
    let loaded = decode(&manifest, &utc());
    // Night 22 has no lights, so the flat of night 21 is not assigned to it; a session taking its own flat changes nothing.
    assert_eq!(loaded.scope_of_url(&flat_b), Some(CaptureScope::all()));
    assert_eq!(loaded.scope_of_url(&flat_a), Some(CaptureScope::all()));
    assert!(loaded.capture_scopes.is_empty());
}
