//! Swift: the parts of `StackVariantTests`, `StackVariantSettingsTests`, `StackVariantCellsTests` and `StackVariantSessionTests` that
//! need no plan or run: the model, the manifest block, the masters a run finds and the default name. The plan, the steps and adopting
//! belong to the pipeline and to the dialog.

mod common;
mod masters_support;
mod results_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use common::TempDir;
use masters_support::MasterFile;
use results_support::{
    NIGHT_A, NIGHT_B, bias_of_a, dark_of_a, flat_cl_of_a, two_nights, variant, variant_id,
};
use serde_json::Value;
use stack_stacking::stack_variant::{
    StackVariant, StackVariantInfo, StackVariantRun, Uuid, VariantChoice, VariantSlot,
};
use stack_stacking::time::Zone;
use stack_stacking::{FrameGroup, FrameProject, MasterKind, MasterLibrary, NoBookmarks};

fn encode(project: &FrameProject) -> (Vec<u8>, Value) {
    let data = project.encoded(&NoBookmarks).unwrap();
    let json = serde_json::from_slice(&data).unwrap();
    (data, json)
}

fn decode(text: &str) -> FrameProject {
    FrameProject::decode(text.as_bytes(), &NoBookmarks, &Zone::utc()).unwrap()
}

fn frames_of(session: Option<&str>, label: Option<&str>) -> VariantChoice {
    VariantChoice::Frames {
        session: session.map(str::to_string),
        label: label.map(str::to_string),
    }
}

fn sessions(ids: &[&str]) -> Option<BTreeSet<String>> {
    Some(ids.iter().map(|id| id.to_string()).collect())
}

// MARK: Model

#[test]
fn a_cell_that_is_the_projects_is_never_stored() {
    let mut variant = StackVariant::new("V");
    variant.set_choice(VariantChoice::None, dark_of_a());
    assert_eq!(variant.choice(&dark_of_a()), VariantChoice::None);
    assert!(!variant.is_empty());
    variant.set_choice(VariantChoice::Project, dark_of_a());
    assert_eq!(variant.choice(&dark_of_a()), VariantChoice::Project);
    assert!(variant.is_empty());
    assert!(
        StackVariant::from_parts(
            variant_id(),
            "V",
            false,
            [(dark_of_a(), VariantChoice::Project)],
            None
        )
        .is_empty()
    );
}

#[test]
fn a_bias_slot_has_no_label_and_a_flat_slot_ignores_the_case_of_its_filter() {
    assert_eq!(
        VariantSlot::new(MasterKind::Bias, Some("x"), None).label,
        None
    );
    let mut variant = StackVariant::new("V");
    variant.set_choice(
        VariantChoice::None,
        VariantSlot::new(MasterKind::Flat, Some("Ha"), None),
    );
    assert_eq!(
        variant.choice(&VariantSlot::new(MasterKind::Flat, Some("HA"), None)),
        VariantChoice::None
    );
    assert_eq!(
        variant.choice(&VariantSlot::new(
            MasterKind::Flat,
            Some("Ha"),
            Some(NIGHT_A)
        )),
        VariantChoice::Project
    );
}

#[test]
fn the_tag_and_the_file_slug_are_made_of_the_id_and_the_name() {
    let one = variant("Flats of 21 Apr / night", []);
    assert_eq!(one.tag(), "v1a2b3c4d");
    assert_eq!(one.file_slug(), "Flats-of-21-Apr-night");
    // Renaming changes the slug, never the tag: the saved steps stay valid.
    let mut renamed = one.clone();
    renamed.name = "Other".to_string();
    assert_eq!(renamed.tag(), one.tag());
    assert_eq!(renamed.file_slug(), "Other");
    assert_eq!(variant("///", []).file_slug(), "v1a2b3c4d");
    assert!(variant(&"x".repeat(100), []).file_slug().len() <= 40);
    // Blanks and dashes run together into one dash; a name that is only blanks has the tag.
    assert_eq!(variant("  a  -  b\tc ", []).file_slug(), "a-b-c");
    assert_eq!(variant("   ", []).file_slug(), "v1a2b3c4d");
}

#[test]
fn a_missing_master_is_listed_as_missing() {
    let mut run = StackVariantRun::new(variant(
        "V",
        [
            (flat_cl_of_a(), VariantChoice::Master("lib-1".into())),
            (dark_of_a(), VariantChoice::Master("lib-2".into())),
            (bias_of_a(), VariantChoice::None),
        ],
    ));
    run.masters
        .insert(flat_cl_of_a(), PathBuf::from("/m/flat.fits"));

    assert_eq!(run.missing_masters(), vec![dark_of_a()]);
}

#[test]
fn a_uuid_reads_in_either_case_and_is_written_in_upper_case() {
    let lower = Uuid::parse("6f2b7c9e-4a55-4b0e-9e9b-5d1d3c4b5a60").unwrap();
    let upper = Uuid::parse("6F2B7C9E-4A55-4B0E-9E9B-5D1D3C4B5A60").unwrap();
    assert_eq!(lower, upper);
    assert_eq!(lower.as_str(), "6F2B7C9E-4A55-4B0E-9E9B-5D1D3C4B5A60");
    for text in [
        "",
        "nope",
        "6F2B7C9E-4A55-4B0E-9E9B-5D1D3C4B5A6",
        "6F2B7C9E4A554B0E9E9B5D1D3C4B5A60",
        "6F2B7C9E-4A55-4B0E-9E9B-5D1D3C4B5A60-1",
        "6F2B7C9E-4A55-4B0E-9E9B-5D1D3C4B5A6G",
    ] {
        assert_eq!(Uuid::parse(text), None, "{text}");
    }
    let fresh = Uuid::generate();
    assert_eq!(Uuid::parse(fresh.as_str()), Some(fresh.clone()));
    assert_ne!(fresh, Uuid::generate());
    // Version 4 layout.
    assert_eq!(&fresh.as_str()[14..15], "4");
}

#[test]
fn the_info_of_a_variant_is_what_a_result_carries_as_json() {
    let info: StackVariantInfo = variant("Night B", []).info();
    let json = serde_json::to_value(&info).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"id": "1A2B3C4D-0000-4000-8000-000000000001", "name": "Night B"})
    );
    let read: StackVariantInfo = serde_json::from_value(json).unwrap();
    assert_eq!(read, info);
    assert!(serde_json::from_str::<StackVariantInfo>(r#"{"id": "x", "name": "N"}"#).is_err());
}

// MARK: Manifest

#[test]
fn the_variants_block_survives_an_encode_and_a_decode() {
    let mut project = FrameProject::new("M31");
    let first = StackVariant::from_parts(
        Uuid::generate(),
        "Flats of night B",
        true,
        [
            (flat_cl_of_a(), frames_of(Some(NIGHT_B), None)),
            (dark_of_a(), VariantChoice::None),
            (
                bias_of_a(),
                VariantChoice::Master("project:master-bias".into()),
            ),
        ],
        None,
    );
    let second = StackVariant::from_parts(
        Uuid::generate(),
        "Library dark",
        false,
        [
            (
                VariantSlot::new(MasterKind::Dark, Some("60"), None),
                frames_of(None, Some("30")),
            ),
            (
                VariantSlot::new(MasterKind::Flat, None, None),
                VariantChoice::Master("lib-9".into()),
            ),
        ],
        None,
    );
    project.variants = vec![first.clone(), second.clone()];

    let (data, json) = encode(&project);
    let loaded = FrameProject::decode(&data, &NoBookmarks, &Zone::utc()).unwrap();

    assert_eq!(loaded.variants, vec![first, second]);
    assert!(loaded.variants[0].stacks && !loaded.variants[1].stacks);
    // The manifest stays at version 1: an older Siderea ignores the block.
    assert_eq!(json["version"], 1);
    assert_eq!(json["variants"].as_array().unwrap().len(), 2);
}

#[test]
fn the_variants_block_is_written_the_way_swift_writes_it() {
    let mut project = FrameProject::new("M31");
    project.variants = vec![
        StackVariant::from_parts(
            variant_id(),
            "Everything",
            true,
            [
                (flat_cl_of_a(), frames_of(Some(NIGHT_B), Some("Ha"))),
                (dark_of_a(), VariantChoice::None),
                (bias_of_a(), VariantChoice::Master("lib-3".into())),
                (
                    VariantSlot::new(MasterKind::Dark, Some("30"), None),
                    frames_of(None, None),
                ),
            ],
            sessions(&[NIGHT_B, NIGHT_A]),
        ),
        StackVariant::from_parts(
            Uuid::parse("0a1b2c3d-0000-4000-8000-000000000002").unwrap(),
            "Off",
            false,
            [],
            None,
        ),
        StackVariant::from_parts(
            Uuid::parse("0A1B2C3D-0000-4000-8000-000000000003").unwrap(),
            "None",
            false,
            [],
            sessions(&[]),
        ),
    ];

    let (_, json) = encode(&project);

    let expected: Value = serde_json::from_str(
        r#"[
          {"id": "1A2B3C4D-0000-4000-8000-000000000001", "name": "Everything", "stacks": true,
           "lightSessions": ["night-2026-04-20", "night-2026-04-21"],
           "choices": [
             {"kind": "bias", "session": "night-2026-04-20", "source": "master", "master": "lib-3"},
             {"kind": "dark", "set": "30", "source": "frames", "from": "all"},
             {"kind": "dark", "set": "60", "session": "night-2026-04-20", "source": "none"},
             {"kind": "flat", "set": "CL", "session": "night-2026-04-20", "source": "frames", "from": "night-2026-04-21", "fromSet": "Ha"}]},
          {"id": "0A1B2C3D-0000-4000-8000-000000000002", "name": "Off"},
          {"id": "0A1B2C3D-0000-4000-8000-000000000003", "name": "None", "lightSessions": []}]"#,
    )
    .unwrap();
    assert_eq!(json["variants"], expected);
}

#[test]
fn a_project_without_variants_writes_no_block_and_an_old_manifest_loads_unchanged() {
    let (_, json) = encode(&FrameProject::new("Old"));
    assert!(json.get("variants").is_none());

    let loaded = decode(r#"{"version":1,"name":"Old","frames":[]}"#);
    assert!(loaded.variants.is_empty());
    assert_eq!(loaded.name, "Old");
}

#[test]
fn a_variant_entry_this_version_cannot_read_is_dropped_without_failing_the_project() {
    let id = Uuid::generate();
    let text = format!(
        r#"{{"version":1,"name":"P","frames":[],"variants":[
          {{"id":"{id}","name":"Kept","stacks":true,"choices":[
            {{"kind":"flat","set":"CL","session":"s","source":"none"}},
            {{"kind":"spectrum","source":"none"}},
            {{"kind":"dark","set":"60","source":"teleport"}},
            {{"kind":"flat","set":"Ha","source":"frames","from":""}},
            {{"kind":"flat","set":"OIII","source":"master","master":""}},
            {{"kind":"bias","source":"master"}}]}},
          {{"id":"not-a-uuid","name":"Broken"}},
          {{"id":"{lower}","name":"Twice"}}]}}"#,
        lower = id.as_str().to_lowercase()
    );

    let loaded = decode(&text);

    let names: Vec<_> = loaded.variants.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names, vec!["Kept"]);
    let kept: BTreeMap<_, _> = loaded.variants[0].choices().clone();
    assert_eq!(
        kept,
        BTreeMap::from([(
            VariantSlot::new(MasterKind::Flat, Some("CL"), Some("s")),
            VariantChoice::None
        )])
    );
}

#[test]
fn a_variant_entry_without_a_name_fails_the_manifest_like_it_does_in_swift() {
    let text = r#"{"version":1,"name":"P","frames":[],"variants":[{"id":"0A1B2C3D-0000-4000-8000-000000000003"}]}"#;
    assert!(FrameProject::decode(text.as_bytes(), &NoBookmarks, &Zone::utc()).is_err());
}

#[test]
fn clearing_a_project_for_a_fresh_start_forgets_its_variants() {
    let mut project = two_nights(&["CL"]);
    project.variants = vec![variant("V", [(dark_of_a(), VariantChoice::None)])];
    project.remove_all_frames();
    assert!(project.variants.is_empty());
}

#[test]
fn the_sessions_of_a_variant_count_as_a_change_and_are_not_an_empty_variant() {
    let mut variant = StackVariant::new("V");
    assert!(variant.is_empty() && variant.light_sessions().is_none());
    variant.set_light_sessions(sessions(&[NIGHT_A]));
    assert!(!variant.is_empty());
    assert_eq!(variant.light_sessions(), sessions(&[NIGHT_A]).as_ref());
    variant.set_light_sessions(None);
    assert!(variant.is_empty());
    // The empty set is a choice too: a variant without lights.
    assert!(!StackVariant::from_parts(variant_id(), "V", false, [], sessions(&[])).is_empty());
}

#[test]
fn the_sessions_of_a_variant_survive_an_encode_and_a_decode_and_an_old_variant_has_none() {
    let mut project = FrameProject::new("M31");
    let only = StackVariant::from_parts(
        Uuid::generate(),
        "Only 20 Apr",
        true,
        [(flat_cl_of_a(), VariantChoice::None)],
        sessions(&[NIGHT_A]),
    );
    let nothing = StackVariant::from_parts(Uuid::generate(), "Nothing", false, [], sessions(&[]));
    let plain = StackVariant::from_parts(
        Uuid::generate(),
        "Plain",
        false,
        [(dark_of_a(), VariantChoice::None)],
        None,
    );
    project.variants = vec![only.clone(), nothing.clone(), plain.clone()];

    let (data, json) = encode(&project);
    let loaded = FrameProject::decode(&data, &NoBookmarks, &Zone::utc()).unwrap();

    assert_eq!(loaded.variants, vec![only, nothing, plain]);
    let chosen: Vec<_> = loaded
        .variants
        .iter()
        .map(|v| v.light_sessions().cloned())
        .collect();
    assert_eq!(chosen, vec![sessions(&[NIGHT_A]), sessions(&[]), None]);
    // The field is only written where the variant chooses sessions, so a variant of version 159 reads back unchanged.
    let written: Vec<_> = json["variants"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry.get("lightSessions").is_some())
        .collect();
    assert_eq!(written, vec![true, true, false]);

    let old = format!(
        r#"{{"version":1,"name":"Old","frames":[],"variants":[{{"id":"{}","name":"Calibration only","stacks":true,"choices":[{{"kind":"flat","set":"CL","source":"none"}}]}}]}}"#,
        Uuid::generate()
    );
    let old_loaded = decode(&old);
    assert_eq!(old_loaded.variants.len(), 1);
    assert!(old_loaded.variants[0].light_sessions().is_none());
    assert_eq!(old_loaded.variants[0].choices().len(), 1);
}

#[test]
fn a_manifest_in_the_order_swift_writes_is_written_back_the_same() {
    let text = r#"{"version":1,"name":"P","frames":[],"variants":[
      {"id":"6E8D2B3A-4C1F-4E57-9A0B-1F2E3D4C5B6A","name":"Without flats","stacks":true,"lightSessions":["night-2026-04-20","night-2026-04-21"],
       "choices":[{"kind":"dark","set":"60","session":"s","source":"frames","from":"all","fromSet":"30"},{"kind":"flat","set":"L","source":"none"}]}]}"#;
    let loaded = decode(text);
    let (_, json) = encode(&loaded);
    let original: Value = serde_json::from_str(text).unwrap();

    assert_eq!(json["variants"], original["variants"]);
}

// MARK: What a run takes

#[test]
fn a_variant_that_is_switched_on_is_stacked_and_one_that_is_off_is_not() {
    let mut project = two_nights(&["CL"]);
    assert!(!project.stacks_variants());
    project.variants = vec![StackVariant::from_parts(
        Uuid::generate(),
        "Off",
        false,
        [(dark_of_a(), VariantChoice::None)],
        None,
    )];
    assert!(!project.stacks_variants());
    project
        .variants
        .push(variant("On", [(flat_cl_of_a(), VariantChoice::None)]));
    assert!(project.stacks_variants());
}

#[test]
fn a_variants_finished_masters_are_found_in_the_library() {
    let root = TempDir::new();
    let library = MasterLibrary::new(root.join("lib"));
    let file = MasterFile::flat()
        .filter(Some("CL"))
        .write(root.path(), "flat.fits");
    let entry = library.add(&file, Some("Flat CL")).unwrap();
    let dark_file = MasterFile::dark().write(root.path(), "dark.fits");
    let dark = library.add(&dark_file, None).unwrap();

    let mut project = two_nights(&["CL"]);
    project.variants = vec![
        variant(
            "Library",
            [
                (flat_cl_of_a(), VariantChoice::Master(entry.id.clone())),
                (dark_of_a(), VariantChoice::Master("lib-gone".into())),
                // The id of a dark library master for a flat cell is not found: the kind has to fit.
                (
                    VariantSlot::new(MasterKind::Flat, Some("Ha"), None),
                    VariantChoice::Master(dark.id.clone()),
                ),
            ],
        ),
        StackVariant::from_parts(
            Uuid::generate(),
            "Off",
            false,
            [(bias_of_a(), VariantChoice::None)],
            None,
        ),
    ];

    let runs = project.variant_runs(&library, None).unwrap();

    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].variant.name, "Library");
    assert_eq!(
        runs[0].masters,
        BTreeMap::from([(flat_cl_of_a(), library.url_for(&entry))])
    );
    assert_eq!(
        runs[0].missing_masters(),
        vec![
            dark_of_a(),
            VariantSlot::new(MasterKind::Flat, Some("Ha"), None)
        ]
    );
    assert_eq!(runs[0].session, None);
}

#[test]
fn without_a_variant_that_stacks_the_library_is_not_read() {
    let root = TempDir::new();
    // A master that lies in the library folder without an index: reading the library lists it and writes the index. So the index
    // shows whether the library was read.
    let folder = root.join("lib");
    MasterFile::flat()
        .filter(Some("CL"))
        .write(&folder, "flat.fits");
    let library = MasterLibrary::new(&folder);
    let index = folder.join("index.json");

    let mut project = two_nights(&["CL"]);
    assert!(project.variant_runs(&library, None).unwrap().is_empty());
    project.variants = vec![StackVariant::from_parts(
        Uuid::generate(),
        "Off",
        false,
        [(dark_of_a(), VariantChoice::None)],
        None,
    )];
    assert!(project.variant_runs(&library, None).unwrap().is_empty());
    assert!(!index.exists());

    project
        .variants
        .push(variant("On", [(dark_of_a(), VariantChoice::None)]));
    assert_eq!(project.variant_runs(&library, None).unwrap().len(), 1);
    assert!(index.exists());
}

#[test]
fn a_variant_that_chooses_its_sessions_stacks_the_frames_of_those_sessions() {
    let project = two_nights(&["CL"]);
    let own = project.stacked_session();
    assert_eq!(own.frames_of(FrameGroup::Lights).len(), 6);

    let plain = project.variant_run(
        &variant("Plain", [(dark_of_a(), VariantChoice::None)]),
        BTreeMap::new(),
    );
    assert_eq!(plain.session, None);

    let only_a =
        StackVariant::from_parts(Uuid::generate(), "Only A", true, [], sessions(&[NIGHT_A]));
    let run = project.variant_run(&only_a, BTreeMap::new());
    let session = run
        .session
        .expect("a variant that chooses its sessions has its own frames");
    let lights: Vec<_> = session
        .frames_of(FrameGroup::Lights)
        .iter()
        .map(|frame| {
            frame
                .url
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(lights, vec!["laCL0.fits", "laCL1.fits", "laCL2.fits"]);
    // Where the project tells its sessions apart the variant does too, even with one session left.
    assert!(!session.session_map.is_empty());
}

// MARK: Default name

#[test]
fn a_default_name_is_the_next_one_no_variant_has() {
    let mut project = two_nights(&["CL"]);
    let first = project.add_variant(" ");
    let second = project.add_variant("");
    let first_id = first.id.clone();
    project.variants.retain(|variant| variant.id != first_id);
    let third = project.add_variant("");
    let named = project.add_variant(" Night B ");

    assert_eq!(first.name, "Variant 1");
    assert_eq!(second.name, "Variant 2");
    // One was deleted; the next free number is not the number of variants plus one.
    assert_eq!(third.name, "Variant 3");
    assert_eq!(named.name, "Night B");
    let names: BTreeSet<_> = project
        .variants
        .iter()
        .map(|variant| variant.name.clone())
        .collect();
    assert_eq!(names.len(), project.variants.len());
    // A new variant is switched off and changes nothing yet.
    assert!(!named.stacks && named.is_empty());
}
