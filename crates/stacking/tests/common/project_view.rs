//! The JSON "view" of a loaded project that the Swift reference cases write (schema: the
//! header of `StackingProjectCases.swift` in the Swift reference, tag v0.9.1), built from the Rust project. Append only:
//! the agents of later blocks (sessions, listing, warnings, matrix, masters) add theirs here.
#![allow(dead_code)]

use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};
use stack_stacking::time::CaptureTime;
use stack_stacking::{FrameGroup, FrameProject, MasterKind};

/// Paths are written as `@CASE@/<path relative to the case folder>` (forward slashes).
pub struct CaseRoot<'a>(pub &'a Path);

impl CaseRoot<'_> {
    pub fn path_text(&self, path: &Path) -> String {
        let relative = path.strip_prefix(self.0).unwrap_or(path);
        let mut text = String::from("@CASE@");
        for component in relative.components() {
            text.push('/');
            text.push_str(&component.as_os_str().to_string_lossy());
        }
        text
    }
}

/// "YYYY-MM-DDTHH:MM:SSZ" of a moment.
pub fn time_text(moment: i64) -> String {
    let second = moment.rem_euclid(86_400);
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        CaptureTime::utc_day(moment),
        second / 3600,
        second % 3600 / 60,
        second % 60
    )
}

fn optional<T: Into<Value>>(value: Option<T>) -> Value {
    value.map_or(Value::Null, Into::into)
}

/// The `manifest` block of the project view. `manifest_text` is the manifest the project was read from (for
/// `stackedLightCount`). The per-frame `scope` is `captureScopeMap()[url].key`.
pub fn manifest_view(project: &FrameProject, manifest_text: &[u8], root: &CaseRoot<'_>) -> Value {
    let mut frames = Vec::new();
    let scopes = project.capture_scope_map();
    for group in FrameGroup::ALL {
        let common = |url: &Path| -> Map<String, Value> {
            let assigned = project
                .capture_scopes
                .get(url)
                .filter(|scope| !scope.is_all())
                .map(|scope| scope.sorted_ids());
            let mut object = Map::new();
            object.insert("path".into(), root.path_text(url).into());
            object.insert("group".into(), group.raw_value().into());
            object.insert("excluded".into(), project.is_excluded(url).into());
            object.insert("kept".into(), project.is_kept(url).into());
            object.insert(
                "assigned".into(),
                assigned.map_or(Value::Null, |ids| json!(ids)),
            );
            object.insert(
                "scope".into(),
                optional(scopes.get(url).map(|scope| scope.key())),
            );
            object.insert(
                "tile".into(),
                optional(project.tile_overrides.get(url).cloned()),
            );
            object
        };
        for frame in project.session[group].iter() {
            let mut object = common(&frame.url);
            let metadata = &frame.info.metadata;
            object.insert("missing".into(), false.into());
            object.insert("exposureTime".into(), optional(metadata.exposure_time));
            object.insert("gain".into(), optional(metadata.gain));
            object.insert(
                "sensorTemperature".into(),
                optional(metadata.sensor_temperature),
            );
            object.insert("width".into(), frame.info.width.into());
            object.insert("height".into(), frame.info.height.into());
            object.insert("channelCount".into(), frame.info.channel_count.into());
            object.insert(
                "bayerPattern".into(),
                optional(metadata.bayer_pattern.map(|pattern| pattern.as_str())),
            );
            object.insert("filter".into(), optional(metadata.filter.clone()));
            object.insert("dateObs".into(), optional(metadata.date_obs.clone()));
            let captured = metadata.date_obs.as_deref().and_then(CaptureTime::parse);
            object.insert("capturedAt".into(), optional(captured.map(time_text)));
            object.insert(
                "usesCameraClock".into(),
                stack_stacking::StackingSession::uses_camera_clock(&frame.url).into(),
            );
            object.insert(
                "pointing".into(),
                metadata
                    .pointing
                    .map_or(Value::Null, |p| json!({"ra": p.ra, "dec": p.dec})),
            );
            frames.push(Value::Object(object));
        }
        for frame in project.missing_in(group) {
            let mut object = common(&frame.url);
            object.insert("missing".into(), true.into());
            object.insert("loadedBefore".into(), optional(frame.loaded_before));
            object.insert(
                "bookmark".into(),
                optional(
                    frame
                        .bookmark
                        .as_deref()
                        .map(|bytes| STANDARD.encode(bytes)),
                ),
            );
            frames.push(Value::Object(object));
        }
    }

    let mut choices: Vec<_> = project.master_choices.iter().collect();
    choices.sort_by(|(left, _), (right, _)| {
        (
            left.kind,
            left.label.as_deref().unwrap_or(""),
            left.session.as_deref().unwrap_or(""),
        )
            .cmp(&(
                right.kind,
                right.label.as_deref().unwrap_or(""),
                right.session.as_deref().unwrap_or(""),
            ))
    });
    let master_choices: Vec<Value> = choices
        .into_iter()
        .map(|(slot, choice)| {
            let (name, master) = match choice {
                stack_stacking::MasterChoice::Accepted(id) => ("accepted", Some(id.clone())),
                stack_stacking::MasterChoice::Declined => ("declined", None),
            };
            json!({"kind": slot.kind.raw_value(), "label": slot.label, "session": slot.session, "choice": name, "master": master})
        })
        .collect();
    let _ = MasterKind::ALL;

    let capture_sessions: Vec<Value> = project
        .capture_sessions
        .iter()
        .map(|s| json!({"id": s.id, "night": s.night, "name": s.name, "excluded": s.is_excluded, "notes": s.notes}))
        .collect();
    let flat_overrides: Vec<Value> = project
        .flat_overrides
        .iter()
        .map(|k| json!({"session": k.session, "filter": k.filter}))
        .collect();
    let settings = &project.stack_settings;
    let mut tiles: Vec<_> = project.tiles.iter().collect();
    tiles.sort_by_key(|tile| tile.number);
    let tiles: Vec<Value> = tiles
        .into_iter()
        .map(|t| {
            json!({"id": t.id, "number": t.number, "ra": t.center.ra, "dec": t.center.dec, "name": t.name,
                   "lastReference": t.last_reference.as_ref().map(|p| root.path_text(p))})
        })
        .collect();
    let variants: Vec<Value> = project
        .variants
        .iter()
        .map(|v| {
            json!({
                "id": v.id.as_str(),
                "name": v.name,
                "stacks": v.stacks,
                "lightSessions": v.light_sessions().map(|sessions| sessions.iter().collect::<Vec<_>>()),
            })
        })
        .collect();

    json!({
        "name": project.name,
        "timeZone": project.time_zone.identifier(),
        "stackedLightCount": FrameProject::stacked_light_count_in_manifest(manifest_text),
        "frames": frames,
        "masterChoices": master_choices,
        "captureSessions": capture_sessions,
        "flatOverrides": flat_overrides,
        "stackSettings": {
            "bayerOverride": settings.bayer_override.map(|p| p.as_str()),
            "reference": settings.reference.as_ref().map(|p| root.path_text(p)),
            "lowSigma": f64::from(settings.low_sigma),
            "highSigma": f64::from(settings.high_sigma),
            "normalizes": settings.normalizes,
            "makesRejectionMap": settings.makes_rejection_map,
            "correctsCosmetics": settings.corrects_cosmetics,
            "addsMastersToLibrary": settings.adds_masters_to_library,
            "mirrorsResults": settings.mirrors_results,
            "mosaic": settings.mosaic,
            "savesDiskSpace": settings.saves_disk_space,
        },
        "tiles": tiles,
        "variants": variants,
    })
}

/// Compares two views the way the Swift schema says: objects by key, arrays in order, numbers numerically. `ignore` lists object
/// keys that are skipped everywhere (blocks this side does not build yet). The error names the first difference.
pub fn compare_views(rust: &Value, swift: &Value, ignore: &[&str]) -> Result<(), String> {
    fn walk(path: &str, rust: &Value, swift: &Value, ignore: &[&str]) -> Result<(), String> {
        match (rust, swift) {
            (Value::Object(left), Value::Object(right)) => {
                let keys: std::collections::BTreeSet<&String> = left
                    .keys()
                    .chain(right.keys())
                    .filter(|key| !ignore.contains(&key.as_str()))
                    .collect();
                for key in keys {
                    let (a, b) = (
                        left.get(key).unwrap_or(&Value::Null),
                        right.get(key).unwrap_or(&Value::Null),
                    );
                    walk(&format!("{path}.{key}"), a, b, ignore)?;
                }
                Ok(())
            }
            (Value::Array(left), Value::Array(right)) => {
                if left.len() != right.len() {
                    return Err(format!(
                        "{path}: {} entries in Rust, {} in Swift",
                        left.len(),
                        right.len()
                    ));
                }
                left.iter()
                    .zip(right)
                    .enumerate()
                    .try_for_each(|(index, (a, b))| walk(&format!("{path}[{index}]"), a, b, ignore))
            }
            (Value::Number(left), Value::Number(right)) => {
                let (a, b) = (
                    left.as_f64().unwrap_or(f64::NAN),
                    right.as_f64().unwrap_or(f64::NAN),
                );
                if (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0) {
                    Ok(())
                } else {
                    Err(format!("{path}: {a} in Rust, {b} in Swift"))
                }
            }
            (a, b) if a == b => Ok(()),
            (a, b) => Err(format!("{path}: {a} in Rust, {b} in Swift")),
        }
    }
    walk("$", rust, swift, ignore)
}

/// `[{session, filter}]` of the lights that run without a flat, sorted by (session, filter ?? "") (Swift: `overrideJSON`).
fn override_view<'a>(
    keys: impl Iterator<Item = &'a stack_stacking::FlatOverrideKey>,
) -> Vec<Value> {
    let mut keys: Vec<_> = keys.collect();
    keys.sort();
    keys.into_iter()
        .map(|key| json!({"session": key.session, "filter": key.filter}))
        .collect()
}

/// The `sessions` block of the project view: `sessionList`, the titles of the scopes and the `SessionMap` of the stacked session
/// (Swift: `sessionsView`). Titles are English (`en_GB` style: "20 Apr 2026").
pub fn sessions_view(project: &FrameProject, root: &CaseRoot<'_>) -> Value {
    let list = project.session_list();
    let scopes = project.capture_scope_map();
    let mut keys: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    keys.insert("all".to_string());
    keys.extend(list.iter().map(|session| session.id.clone()));
    keys.extend(scopes.values().map(|scope| scope.key()));
    if list.len() >= 2 {
        keys.insert(
            stack_stacking::CaptureScope::new(
                [list[0].id.clone(), list[1].id.clone()]
                    .into_iter()
                    .collect(),
            )
            .key(),
        );
    }
    let titles: Vec<Value> = keys
        .iter()
        .map(|key| {
            let scope = if key == "all" {
                stack_stacking::CaptureScope::all()
            } else {
                stack_stacking::CaptureScope::new(
                    stack_stacking::CaptureScope::ids_of_key(key)
                        .into_iter()
                        .collect(),
                )
            };
            json!({"key": key, "title": project.title_of(&scope)})
        })
        .collect();
    let map = project.stacked_session().session_map;
    let mut map_scopes: Vec<(String, String)> = map
        .scopes
        .iter()
        .map(|(url, scope)| (root.path_text(url), scope.key()))
        .collect();
    map_scopes.sort();
    json!({
        "sessionList": list.iter().map(|session| json!({
            "id": session.id, "night": session.night, "name": session.name, "excluded": session.is_excluded,
            "notes": session.notes, "title": session.title(), "fileLabel": session.file_label(),
        })).collect::<Vec<_>>(),
        "scopeTitles": titles,
        "stacked": {
            "isEmpty": map.is_empty(),
            "order": map.order,
            "titles": map.titles,
            "labels": map.labels,
            "withoutFlat": override_view(map.without_flat.iter()),
            "autoFlatNights": map.auto_flat_nights.iter().collect::<Vec<_>>(),
            "scopes": map_scopes.into_iter().map(|(path, key)| json!({"path": path, "key": key})).collect::<Vec<_>>(),
        },
    })
}

// MARK: Frame import and listing blocks (frame import agent)

/// Swift's `FrameType.rawValue`.
fn frame_type_name(frame_type: stack_core::FrameType) -> &'static str {
    match frame_type {
        stack_core::FrameType::Light => "light",
        stack_core::FrameType::Dark => "dark",
        stack_core::FrameType::Flat => "flat",
        stack_core::FrameType::Bias => "bias",
        stack_core::FrameType::DarkFlat => "darkFlat",
    }
}

/// One block (`unsorted` / `asLight`) of an `import.folder` case: what `StackingSession::scan` made of the batch (Swift:
/// `writeImportCase`'s `block`).
pub fn import_view(result: &stack_stacking::FrameImport, root: &CaseRoot<'_>) -> Value {
    let added: Vec<Value> = result
        .added
        .iter()
        .map(|(frame, group)| {
            let metadata = &frame.info.metadata;
            json!({
                "path": root.path_text(&frame.url), "group": group.raw_value(),
                "width": frame.info.width, "height": frame.info.height, "channelCount": frame.info.channel_count,
                "frameType": metadata.frame_type.map(frame_type_name), "exposureTime": metadata.exposure_time,
                "filter": metadata.filter, "dateObs": metadata.date_obs,
            })
        })
        .collect();
    let rejected: Vec<Value> = result
        .rejected
        .iter()
        .map(|(url, reason)| json!({"path": root.path_text(url), "reason": reason}))
        .collect();
    json!({
        "added": added, "rejected": rejected, "duplicates": result.duplicates, "wasCancelled": result.was_cancelled,
    })
}

fn listing_node_view(
    node: &stack_stacking::frame_listing::ListingNode,
    root: &CaseRoot<'_>,
) -> Value {
    json!({
        "id": node.id, "level": node.level.name(), "title": node.title, "count": node.count,
        "scope": node.scope.as_ref().map(|scope| scope.key()), "isExcluded": node.is_excluded,
        "children": node.children.iter().map(|child| listing_node_view(child, root)).collect::<Vec<_>>(),
        "rows": node.rows.iter().map(|row| root.path_text(&row.url)).collect::<Vec<_>>(),
    })
}

/// The `listing` block of the project view: `FrameListing.groups(of:)` and `summary(of:)` (Swift: `listingView`).
pub fn listing_view(project: &FrameProject, root: &CaseRoot<'_>) -> Value {
    use stack_stacking::frame_listing::FrameListing;
    let groups: Vec<Value> = FrameListing::groups_of(project)
        .iter()
        .map(|group| {
            json!({
                "group": group.group.raw_value(), "name": group.group.name(), "count": group.count(),
                "excludedCount": group.excluded_count(), "stackedCount": group.stacked_count(),
                "rows": group.rows.iter().map(|row| json!({
                    "path": root.path_text(&row.url), "exposure": row.exposure, "gain": row.gain, "temperature": row.temperature,
                    "isMissing": row.is_missing, "isExcluded": row.is_excluded, "isInExcludedSession": row.is_in_excluded_session,
                    "captureTime": row.capture_time, "detail": FrameListing::detail_of_row(row),
                })).collect::<Vec<_>>(),
                "nodes": group.nodes.iter().map(|node| listing_node_view(node, root)).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({"summary": FrameListing::summary_of(project), "groups": groups})
}

// MARK: Checks blocks (checks agent)

/// One `warnings` block: a list of stack warnings (Swift: `warningsView`).
pub fn warnings_view(warnings: &[stack_stacking::StackingWarning], root: &CaseRoot<'_>) -> Value {
    Value::Array(
        warnings
            .iter()
            .map(|warning| {
                json!({
                    "severity": warning.severity.raw_value(),
                    "message": warning.message,
                    "frames": warning.frames.iter().map(|path| root.path_text(path)).collect::<Vec<_>>(),
                    "calibration": warning.calibration.map(MasterKind::raw_value),
                    "lights": warning.lights.iter().map(|path| root.path_text(path)).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

fn slot_view(slot: &stack_stacking::MasterSlot) -> Value {
    json!({ "kind": slot.kind.raw_value(), "label": slot.label, "session": slot.session })
}

/// The `matrix` block: `FrameProject.calibrationMatrix(masters:warnings:)` as the Swift reference writes it (columns, rows with their
/// cells in column order, the checks and the result). The master texts, the VoiceOver labels and the popover are not in the view.
pub fn matrix_view(matrix: &stack_stacking::CalibrationMatrix, root: &CaseRoot<'_>) -> Value {
    let paths = |paths: &[std::path::PathBuf]| -> Vec<String> {
        paths.iter().map(|path| root.path_text(path)).collect()
    };
    json!({
        "isOneSession": matrix.is_one_session,
        "columns": matrix.columns.iter().map(|column| json!({
            "id": column.id,
            "kind": column.kind.raw_value(),
            "label": column.label,
            "title": column.title,
        })).collect::<Vec<_>>(),
        "rows": matrix.rows.iter().map(|row| json!({
            "id": row.id,
            "title": row.title,
            "subtitle": row.subtitle,
            "isExcluded": row.is_excluded,
            "lights": row.lights,
            "cells": row.cells.iter().map(|cell| json!({
                "column": cell.id.column,
                "origin": cell.origin.raw_value(),
                "text": cell.text,
                "detail": cell.detail,
                "frameCount": cell.frame_count,
                "warns": cell.warns,
                "slot": cell.slot.as_ref().map(slot_view),
                "sourceFrames": paths(&cell.source_frames),
                "lightFrames": paths(&cell.light_frames),
                "master": cell.master.as_ref().map(|master| master.id.clone()),
                "checks": cell.checks,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "checks": matrix.checks.iter().map(|check| json!({
            "id": check.id,
            "severity": check.severity.raw_value(),
            "message": check.message,
            "cells": check.cells.iter()
                .map(|cell| json!({ "session": cell.session, "column": cell.column }))
                .collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "result": {
            "stackCount": matrix.result.stack_count,
            "stacks": matrix.result.stacks,
            "built": matrix.result.built.iter().map(slot_view).collect::<Vec<_>>(),
            "fromLibrary": matrix.result.from_library,
            "fromProject": matrix.result.from_project,
            "text": matrix.result.text,
        },
    })
}

// MARK: Masters blocks (masters agent)

fn validity_view(validity: &stack_stacking::MasterValidity) -> Value {
    json!({ "from": validity.from, "until": validity.until })
}

/// One `Entry` of the library view: the master as stored plus what `effectiveValidity` and `capturedNight` make of it in `zone`
/// (Swift: `masterJSON`).
pub fn master_entry_view(
    entry: &stack_stacking::MasterEntry,
    zone: &stack_stacking::time::Zone,
) -> Value {
    json!({
        "id": entry.id,
        "name": entry.name,
        "kind": entry.kind.raw_value(),
        "camera": entry.camera,
        "gain": entry.gain,
        "iso": entry.iso,
        "temperature": entry.temperature,
        "exposureTime": entry.exposure_time,
        "width": entry.width,
        "height": entry.height,
        "channelCount": entry.channel_count,
        "filter": entry.filter,
        "isBiasSubtracted": entry.is_bias_subtracted,
        "createdAt": time_text(entry.created_at),
        "sourceFrameCount": entry.source_frame_count,
        "capturedAt": entry.captured_at.map(time_text),
        "usesCameraClock": entry.uses_camera_clock,
        "validity": entry.validity.as_ref().map(validity_view),
        "effectiveValidity": validity_view(&entry.effective_validity(zone)),
        "capturedNight": entry.captured_night(zone),
        "origin": if entry.origin.is_project() { "project" } else { "library" },
    })
}

/// The `masters` block (`holdsLibrary`, `entries`, `sections`) of a library folder as `masters()` returns it (Swift:
/// `libraryView`). `masters` are the entries already read, from a copy of the folder.
pub fn library_view(
    folder: &Path,
    masters: &[stack_stacking::MasterEntry],
    zone: &stack_stacking::time::Zone,
    style: stack_stacking::time::TextStyle,
) -> Value {
    let sections =
        stack_stacking::MasterListing::sections(masters, &Default::default(), zone, style);
    json!({
        "holdsLibrary": stack_stacking::MasterLibrary::holds_library(folder),
        "entries": masters.iter().map(|entry| master_entry_view(entry, zone)).collect::<Vec<_>>(),
        "sections": sections.iter().map(|section| json!({
            "kind": section.kind.raw_value(),
            "title": section.title(),
            "rows": section.rows.iter().map(|row| json!({
                "id": row.id(),
                "values": row.values,
                "details": row.details,
                "isUsedByProject": row.is_used_by_project,
                "validityFrom": row.validity.from,
                "validityUntil": row.validity.until,
                "validityText": row.validity_text,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

fn match_view(found: &stack_stacking::MasterMatch) -> Value {
    json!({
        "id": found.entry.id,
        "distance": found.distance,
        "fits": found.fits(),
        "reasons": found.reasons.iter().map(|reason| json!({
            "criterion": reason.criterion.raw_name(),
            "outcome": reason.outcome.raw_name(),
            "message": reason.message,
        })).collect::<Vec<_>>(),
    })
}

/// One `Suggestion` of the matching view (Swift: `suggestionJSON`); `has_bias` is `None` for the suggestions of a project, which
/// work it out themselves and do not write it.
pub fn suggestion_view(
    suggestion: &stack_stacking::MasterSuggestion,
    has_bias: Option<bool>,
) -> Value {
    let (choice, choice_master) = match &suggestion.choice {
        Some(stack_stacking::MasterChoice::Accepted(id)) => (json!("accepted"), json!(id)),
        Some(stack_stacking::MasterChoice::Declined) => (json!("declined"), Value::Null),
        None => (Value::Null, Value::Null),
    };
    let mut view = json!({
        "slot": slot_view(&suggestion.slot),
        "matches": suggestion.matches.iter().map(match_view).collect::<Vec<_>>(),
        "rejected": suggestion.rejected.iter().map(match_view).collect::<Vec<_>>(),
        "assigned": suggestion.assigned.as_ref().map(match_view),
        "proposal": suggestion.proposal().map(|found| found.entry.id.clone()),
        "choice": choice,
        "choiceMaster": choice_master,
    });
    if let Some(has_bias) = has_bias {
        view["hasBias"] = json!(has_bias);
    }
    view
}
