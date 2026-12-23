//! Swift cross-check of the stack variants and the result names (SIDEREA-247): the cases `stacking.results.*` of the committed reference
//! set (`StackResultsCases.swift`, written by the Swift reference, tag v0.9.1) hold what the Swift code writes for a project with
//! variants, the tag and file slug of variant names and the file names of saved stacks.

mod common;
mod results_support;

use std::path::{Path, PathBuf};

use common::TempDir;
use results_support::image;
use serde_json::Value;
use stack_stacking::project_results::{ProjectResults, ResultName};
use stack_stacking::stack_variant::{StackVariant, StackVariantInfo, Uuid, VariantChoice};
use stack_stacking::time::Zone;
use stack_stacking::{FrameProject, NoBookmarks};

fn case(name: &str) -> Value {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/reference/small/cases")
        .join(format!("stacking.results.{name}.json"));
    let data = std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "{}: {error} (the committed reference set is incomplete)",
            path.display()
        )
    });
    serde_json::from_slice(&data).expect("a case file")
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string)
}

#[test]
fn the_variants_swift_writes_are_read_the_same_and_written_back_byte_for_byte() {
    let case = case("variants");
    let manifest = case["values"]["manifest"].as_str().expect("a manifest");
    let berlin = Zone::from_identifier("Europe/Berlin").unwrap();

    let project = FrameProject::decode(manifest.as_bytes(), &NoBookmarks, &berlin).unwrap();

    let expected = case["values"]["variants"].as_array().unwrap();
    assert_eq!(project.variants.len(), expected.len());
    for (variant, expected) in project.variants.iter().zip(expected) {
        assert_eq!(variant.id.as_str(), expected["id"].as_str().unwrap());
        assert_eq!(variant.name, expected["name"].as_str().unwrap());
        assert_eq!(variant.stacks, expected["stacks"].as_bool().unwrap());
        let sessions: Option<Vec<String>> = expected["lightSessions"].as_array().map(|list| {
            list.iter()
                .map(|id| id.as_str().unwrap().to_string())
                .collect()
        });
        assert_eq!(
            variant
                .light_sessions()
                .map(|set| set.iter().cloned().collect::<Vec<_>>()),
            sessions,
            "{}",
            variant.name
        );
        let choices: Vec<_> = variant.choices().iter().collect();
        let expected_choices = expected["choices"].as_array().unwrap();
        assert_eq!(choices.len(), expected_choices.len(), "{}", variant.name);
        for ((slot, choice), expected) in choices.into_iter().zip(expected_choices) {
            assert_eq!(slot.kind.raw_value(), expected["kind"].as_str().unwrap());
            assert_eq!(slot.label, text(&expected["label"]));
            assert_eq!(slot.session, text(&expected["session"]));
            let (kind, from_session, from_label, master) = match choice {
                VariantChoice::Frames { session, label } => {
                    ("frames", session.clone(), label.clone(), None)
                }
                VariantChoice::Master(id) => ("master", None, None, Some(id.clone())),
                VariantChoice::None => ("none", None, None, None),
                VariantChoice::Project => unreachable!("never stored"),
            };
            assert_eq!(kind, expected["choice"].as_str().unwrap());
            assert_eq!(from_session, text(&expected["fromSession"]));
            assert_eq!(from_label, text(&expected["fromLabel"]));
            assert_eq!(master, text(&expected["master"]));
        }
    }

    let written = String::from_utf8(project.encoded(&NoBookmarks).unwrap()).unwrap();
    assert_eq!(written, manifest);
}

#[test]
fn the_tag_and_the_file_slug_of_a_name_are_the_ones_swift_makes() {
    let case = case("slugs");
    let names = case["values"]["names"].as_array().unwrap();
    assert!(names.len() > 20);
    for entry in names {
        let info = StackVariantInfo {
            id: Uuid::parse(entry["id"].as_str().unwrap()).unwrap(),
            name: entry["name"].as_str().unwrap().to_string(),
        };
        assert_eq!(
            info.tag(),
            entry["tag"].as_str().unwrap(),
            "{:?}",
            info.name
        );
        assert_eq!(
            info.file_slug(),
            entry["slug"].as_str().unwrap(),
            "{:?}",
            info.name
        );
        let variant = StackVariant::from_parts(info.id.clone(), info.name.clone(), false, [], None);
        assert_eq!(variant.file_slug(), info.file_slug());
    }
}

#[test]
fn a_saved_stack_gets_the_name_swift_gives_it() {
    let case = case("names");
    let names = case["values"]["names"].as_array().unwrap();
    assert!(names.len() > 20);
    for entry in names {
        let root = TempDir::new();
        let results = ProjectResults::new(root.join("results"));
        let filter = entry["filter"].as_str();
        let variant = entry["variant"].as_str();
        let saved = results
            .save(
                &image(0.5),
                &ResultName {
                    project_name: entry["project"].as_str().unwrap(),
                    filter,
                    mosaic: entry["mosaic"].as_bool().unwrap(),
                    variant,
                },
                entry["seconds"].as_i64().unwrap(),
            )
            .unwrap();
        assert_eq!(saved.name(), entry["name"].as_str().unwrap(), "{entry}");
    }
}
