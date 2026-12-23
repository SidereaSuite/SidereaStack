//! Swift cross-check of the master library and the matching (SIDEREA-246): the cases `stacking.project.masters.library` and
//! `stacking.project.masters.matching` of the committed reference set, from the files Swift wrote (schema: the header of
//! `StackingProjectCases.swift`). The cases were written by the Swift reference (tag v0.9.1); while the set has none, the tests say so
//! and pass.

mod common;

use std::path::{Path, PathBuf};

use common::TempDir;
use common::project_view::{compare_views, library_view, master_entry_view, suggestion_view};
use serde_json::Value;
use stack_stacking::time::{TextStyle, Zone};
use stack_stacking::{
    FrameProject, MasterChoice, MasterKind, MasterLibrary, MasterMatchReference, MasterMatcher,
    MasterSlot, NoBookmarks, ProjectMasters,
};

fn set_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/reference/small")
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("a case folder").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("a copy");
        }
    }
}

fn place_manifests(folder: &Path, replacement: &str) {
    for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            place_manifests(&path, replacement);
        } else if path.extension().is_some_and(|ext| ext == "siderea") {
            let text = std::fs::read_to_string(&path).expect("a manifest");
            std::fs::write(&path, text.replace("@CASE@", replacement)).expect("a manifest");
        }
    }
}

/// The case file and a copy of its folder (reading a library repairs the index, which the copy absorbs); `None` while the set has
/// no such case.
fn load_case(id: &str) -> Option<(TempDir, PathBuf, Value)> {
    let file = set_dir().join("cases").join(format!("{id}.json"));
    if !file.exists() {
        eprintln!("no case {id} in testdata/reference/small: the committed set lacks it");
        return None;
    }
    let case: Value = serde_json::from_slice(&std::fs::read(&file).expect("a case")).expect("JSON");
    let temporary = TempDir::new();
    let folder = temporary
        .path()
        .canonicalize()
        .expect("a temporary folder")
        .join("case");
    copy_folder(
        &set_dir().join(case["parameters"]["root"].as_str().expect("a case root")),
        &folder,
    );
    place_manifests(&folder, &folder.to_string_lossy());
    Some((temporary, folder, case))
}

fn berlin() -> Zone {
    Zone::from_identifier("Europe/Berlin").unwrap()
}

#[test]
fn the_libraries_of_the_case_read_like_swift() {
    let Some((_keep, folder, case)) = load_case("stacking.project.masters.library") else {
        return;
    };
    let zone = berlin();
    for name in case["parameters"]["libraries"]
        .as_array()
        .expect("libraries")
    {
        let name = name.as_str().expect("a library name");
        let library_folder = folder.join(name);
        let holds = MasterLibrary::holds_library(&library_folder);
        let masters = MasterLibrary::new(&library_folder)
            .masters()
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let mut view = library_view(&library_folder, &masters, &zone, TextStyle::Gb);
        // `holdsLibrary` is asked of the original folder in Swift; the copy is the same here.
        view["holdsLibrary"] = Value::Bool(holds);
        if let Err(difference) = compare_views(&view, &case["values"]["libraries"][name], &[]) {
            panic!("{name}: the library view differs: {difference}");
        }
    }
}

#[test]
fn the_masters_folder_of_a_project_reads_like_swift() {
    let Some((_keep, folder, case)) = load_case("stacking.project.masters.library") else {
        return;
    };
    let name = case["parameters"]["project_masters"]
        .as_str()
        .expect("a folder");
    let zone = berlin();
    let masters = ProjectMasters::new(folder.join(name)).masters();
    let view = Value::Array(
        masters
            .iter()
            .map(|entry| master_entry_view(entry, &zone))
            .collect(),
    );
    if let Err(difference) = compare_views(&view, &case["values"]["projectMasters"], &[]) {
        panic!("the project masters differ: {difference}");
    }
}

fn reference_of(parameters: &Value) -> MasterMatchReference {
    let text = |key: &str| parameters[key].as_str().map(str::to_string);
    let number = |key: &str| parameters[key].as_f64();
    let size = |key: &str| parameters[key].as_u64().expect("a size") as usize;
    let mut reference =
        MasterMatchReference::new(size("width"), size("height"), size("channelCount"));
    reference.camera = text("camera");
    reference.gain = number("gain");
    reference.iso = number("iso");
    reference.exposure_time = number("exposureTime");
    reference.temperature = number("temperature");
    reference.filter = text("filter");
    reference.nights = parameters["nights"]
        .as_array()
        .expect("nights")
        .iter()
        .map(|night| night.as_str().expect("a night").to_string())
        .collect();
    reference.time_zone =
        Zone::from_identifier(parameters["timeZone"].as_str().expect("a zone")).unwrap();
    reference.style = TextStyle::Gb;
    reference
}

fn slot_of(parameters: &Value) -> MasterSlot {
    let kind = match parameters["kind"].as_str().expect("a kind") {
        "bias" => MasterKind::Bias,
        "dark" => MasterKind::Dark,
        _ => MasterKind::Flat,
    };
    MasterSlot::new(
        kind,
        parameters["label"].as_str(),
        parameters["session"].as_str(),
    )
}

fn choice_of(parameters: &Value) -> Option<MasterChoice> {
    match parameters {
        Value::Null => None,
        Value::String(text) if text == "declined" => Some(MasterChoice::Declined),
        other => Some(MasterChoice::Accepted(
            other["accepted"]
                .as_str()
                .expect("an accepted master")
                .to_string(),
        )),
    }
}

#[test]
fn the_suggestions_of_the_case_read_like_swift() {
    let Some((_keep, folder, case)) = load_case("stacking.project.masters.matching") else {
        return;
    };
    let masters = MasterLibrary::new(folder.join("masters"))
        .masters()
        .expect("the library");

    let references = case["parameters"]["references"]
        .as_object()
        .expect("references");
    assert!(!references.is_empty());
    for (name, scenario) in references {
        let has_bias = scenario["hasBias"].as_bool().expect("hasBias");
        let suggestion = MasterMatcher::suggestion(
            &slot_of(&scenario["slot"]),
            &masters,
            &reference_of(&scenario["reference"]),
            has_bias,
            choice_of(&scenario["choice"]).as_ref(),
        );
        let view = suggestion_view(&suggestion, Some(has_bias));
        if let Err(difference) = compare_views(&view, &case["values"]["direct"][name], &[]) {
            panic!("{name}: the suggestion differs: {difference}");
        }
    }

    // The suggestions of the project against the library.
    let entry = &case["parameters"]["projects"][0];
    let zone =
        Zone::from_identifier(entry["fallback_time_zone"].as_str().unwrap_or("UTC")).unwrap();
    let data = std::fs::read(folder.join(entry["manifest"].as_str().expect("a manifest")))
        .expect("a manifest");
    let project = FrameProject::decode(&data, &NoBookmarks, &zone).expect("a project");
    let view = Value::Array(
        project
            .master_suggestions(&masters)
            .iter()
            .map(|suggestion| suggestion_view(suggestion, None))
            .collect(),
    );
    if let Err(difference) = compare_views(&view, &case["values"]["project"], &[]) {
        panic!("the suggestions of the project differ: {difference}");
    }
}
