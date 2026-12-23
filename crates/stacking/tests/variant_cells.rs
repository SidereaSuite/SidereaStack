//! Swift: `StackVariantCellsTests` and the model, plan and dialog parts of `StackVariantSessionTests` (SIDEREA-254): what the variants
//! dialog shows for a cell, which cells and sessions are orphaned, and the plan of a variant that chooses its sessions.
//! The default name of a variant is English only (localisation is SIDEREA-252).

mod common;
mod results_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use common::TempDir;
use results_support::{NIGHT_A, NIGHT_B, dark_of_a, flat_cl_of_a, frame, two_nights, variant};
use stack_core::FrameType;
use stack_stacking::calibration_matrix::{CalibrationMatrix, built_master_slots};
use stack_stacking::master_library::MasterLibrary;
use stack_stacking::pipeline_plan::Plan;
use stack_stacking::pipeline_variants::VariantEffect;
use stack_stacking::stack_variant::{
    StackVariant, StackVariantInfo, StackVariantRun, Uuid, VariantChoice, VariantSlot,
};
use stack_stacking::stack_variant_cells::VariantCellRow;
use stack_stacking::{FrameGroup, FrameProject, MasterKind, StackingPipeline, StackingSettings};

fn frames_of(session: Option<&str>, label: Option<&str>) -> VariantChoice {
    VariantChoice::Frames {
        session: session.map(str::to_string),
        label: label.map(str::to_string),
    }
}

fn other(choices: impl IntoIterator<Item = (VariantSlot, VariantChoice)>) -> StackVariant {
    variant("Other night", choices)
}

fn matrix(project: &FrameProject) -> CalibrationMatrix {
    project.calibration_matrix(&[], &[], &built_master_slots)
}

fn sessions(ids: &[&str]) -> Option<BTreeSet<String>> {
    Some(ids.iter().map(|id| id.to_string()).collect())
}

fn session_variant(
    name: &str,
    stacks: bool,
    choices: impl IntoIterator<Item = (VariantSlot, VariantChoice)>,
    light_sessions: Option<BTreeSet<String>>,
) -> StackVariant {
    StackVariant::from_parts(Uuid::generate(), name, stacks, choices, light_sessions)
}

// MARK: - StackVariantCellsTests

#[test]
fn every_cell_a_session_of_the_lights_needs_is_a_cell_of_a_variant_and_knows_its_options() {
    let project = two_nights(&["CL"]);
    let rows = VariantCellRow::rows(&matrix(&project), &project, &[]);

    // Two sessions, flat CL, dark 60 s and bias each.
    assert_eq!(rows.len(), 6);
    let flat_of_a = rows
        .iter()
        .find(|row| row.slot == flat_cl_of_a())
        .expect("the flat of A");
    // The flats of both nights are offered, each with its frames; "without flat" last.
    assert_eq!(
        flat_of_a
            .frames
            .iter()
            .map(|option| option.choice.clone())
            .collect::<Vec<_>>(),
        [
            frames_of(Some(NIGHT_A), None),
            frames_of(Some(NIGHT_B), None)
        ]
    );
    assert_eq!(
        flat_of_a
            .frames
            .iter()
            .map(|option| option.detail.as_str())
            .collect::<Vec<_>>(),
        ["2 frames", "2 frames"]
    );
    assert_eq!(
        flat_of_a
            .options()
            .last()
            .map(|option| option.choice.clone()),
        Some(VariantChoice::None)
    );
    assert_eq!(flat_of_a.none.title, "Without flat");
    // The ids of the menu entries are the choices' stable ids, and a choice that is not on offer has a word of its own.
    assert_eq!(
        flat_of_a.selection_id_of(&VariantChoice::Project),
        "project"
    );
    assert_eq!(
        flat_of_a.selection_id_of(&frames_of(Some(NIGHT_B), None)),
        format!("frames|{NIGHT_B}|")
    );
    let gone = VariantChoice::Master("gone".to_string());
    assert_eq!(flat_of_a.selection_id_of(&gone), "unavailable");
    assert_eq!(flat_of_a.title_of(&gone), "Unavailable");
    assert_eq!(
        flat_of_a.choice_for_selection(&format!("frames|{NIGHT_B}|"), VariantChoice::Project),
        frames_of(Some(NIGHT_B), None)
    );
    assert_eq!(
        flat_of_a.choice_for_selection("unavailable", gone.clone()),
        gone
    );
}

#[test]
fn a_cell_that_left_the_project_is_orphaned_and_not_counted() {
    let project = two_nights(&["CL"]);
    let stale = VariantSlot::new(MasterKind::Flat, Some("Ha"), Some(NIGHT_A));
    let gone = VariantSlot::new(MasterKind::Dark, Some("60"), Some("night-2020-01-01"));
    let adopted = variant(
        "Mixed",
        [
            (flat_cl_of_a(), VariantChoice::None),
            (stale.clone(), VariantChoice::None),
            (gone.clone(), VariantChoice::None),
        ],
    );
    let current = matrix(&project);

    assert_eq!(
        adopted
            .orphaned_slots(&current)
            .into_iter()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([stale.clone(), gone.clone()])
    );
    assert_eq!(adopted.change_count(&current), 1);
    assert_eq!(adopted.summary(&current, None), "1 change");
    assert_eq!(
        adopted.clearing(&[stale, gone], &[]).choices().clone(),
        BTreeMap::from([(flat_cl_of_a(), VariantChoice::None)])
    );
    // A cell of all sessions is there while any session has it.
    let all_cl = VariantSlot::new(MasterKind::Flat, Some("CL"), None);
    assert!(
        other([(all_cl, VariantChoice::None)])
            .orphaned_slots(&current)
            .is_empty()
    );
    let all_ha = VariantSlot::new(MasterKind::Flat, Some("Ha"), None);
    assert_eq!(
        other([(all_ha, VariantChoice::None)])
            .orphaned_slots(&current)
            .len(),
        1
    );
}

#[test]
fn the_summary_names_the_number_of_changes_and_says_when_a_run_would_not_stack_it() {
    let current = matrix(&two_nights(&["CL"]));
    let none = VariantEffect {
        variant: StackVariantInfo {
            id: Uuid::generate(),
            name: "x".to_string(),
        },
        changes: false,
        filters: Vec::new(),
        unmet: Vec::new(),
        without_lights: Vec::new(),
    };

    assert_eq!(other([]).summary(&current, None), "No changes");
    assert_eq!(
        other([
            (flat_cl_of_a(), VariantChoice::None),
            (dark_of_a(), VariantChoice::None)
        ])
        .summary(&current, None),
        "2 changes"
    );
    assert_eq!(
        other([(flat_cl_of_a(), VariantChoice::None)]).summary(&current, Some(&none)),
        "1 change · not stacked"
    );
    // Without changes the note about stacking does not apply.
    assert_eq!(other([]).summary(&current, Some(&none)), "No changes");
}

#[test]
fn the_effects_of_a_projects_variants_are_found_whether_or_not_they_are_switched_on() {
    let mut project = two_nights(&["CL"]);
    let root = TempDir::new();
    let mut changing = variant(
        "Night B flats",
        [(flat_cl_of_a(), frames_of(Some(NIGHT_B), None))],
    );
    changing = StackVariant::from_parts(
        changing.id.clone(),
        changing.name.clone(),
        false,
        changing.choices().clone(),
        None,
    );
    project.variants = vec![changing.clone()];
    let library = MasterLibrary::new(root.join("lib"));

    let effects = project.variant_effects(&library, None).expect("effects");

    assert!(effects[&changing.id].changes);
    assert_eq!(effects[&changing.id].filters, [Some("CL".to_string())]);
    project.stack_settings.mosaic = true;
    assert!(
        project
            .variant_effects(&library, None)
            .expect("effects")
            .is_empty()
    );
}

// MARK: - StackVariantSessionTests: the model

#[test]
fn the_choice_of_sessions_counts_as_a_change_and_is_not_an_empty_variant() {
    let mut variant = StackVariant::new("V");
    assert!(variant.is_empty() && variant.light_sessions().is_none());
    variant.set_light_sessions(sessions(&[NIGHT_A]));
    assert!(!variant.is_empty() && variant.light_sessions() == sessions(&[NIGHT_A]).as_ref());
    variant.set_light_sessions(None);
    assert!(variant.is_empty());
    // The empty set is a choice too: a variant without lights.
    assert!(!session_variant("V", false, [], sessions(&[])).is_empty());
}

// MARK: - The plan

/// Night A has lights in CL and Ha, night B in CL alone.
fn ha_only_on_a() -> FrameProject {
    let mut project = two_nights(&["CL"]);
    for index in 0..3 {
        project.session.restore(
            frame(
                &format!("laHa{index}"),
                FrameType::Light,
                Some("Ha"),
                Some(60.0),
                Some(&format!("2026-04-20T23:0{index}:00")),
            ),
            FrameGroup::Lights,
        );
    }
    let mut flats = BTreeSet::new();
    for index in 0..2 {
        let flat = frame(
            &format!("faHa{index}"),
            FrameType::Flat,
            Some("Ha"),
            Some(1.0),
            Some(&format!("2026-04-20T18:3{index}:00")),
        );
        flats.insert(flat.url.clone());
        project.session.restore(flat, FrameGroup::Flats);
    }
    project.assign(&flats, &stack_stacking::CaptureScope::session(NIGHT_A));
    project
}

fn plan_of(variant: &StackVariant, project: &FrameProject) -> Plan {
    let session = project.stacked_session();
    let baseline = Plan::new(&session, &StackingSettings::default());
    Plan::for_variant(
        &session,
        &StackingSettings::default(),
        &project.variant_run(variant, BTreeMap::new()),
        &baseline,
    )
}

fn settings_of(runs: Vec<StackVariantRun>) -> StackingSettings {
    StackingSettings {
        variants: runs,
        ..StackingSettings::default()
    }
}

fn lights_of(project: &FrameProject, prefix: &str) -> Vec<PathBuf> {
    project
        .session
        .frames_of(FrameGroup::Lights)
        .iter()
        .map(|frame| frame.url.clone())
        .filter(|url| {
            url.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(prefix))
        })
        .collect()
}

#[test]
fn a_variant_of_one_session_stacks_only_that_sessions_lights_and_the_projects_calibration_of_them()
{
    let project = two_nights(&["CL"]);
    let only_a = session_variant("Only A", true, [], sessions(&[NIGHT_A]));
    let project_basis =
        StackingPipeline::stack_bases(&project.stacked_session(), &StackingSettings::default())
            .remove(0);

    let variant_plan = plan_of(&only_a, &project);

    assert_eq!(variant_plan.active_unit_indexes().len(), 1);
    let groups = variant_plan.active_groups();
    assert_eq!(
        groups
            .iter()
            .map(|group| group.session.clone())
            .collect::<Vec<_>>(),
        [Some(NIGHT_A.to_string())]
    );
    assert_eq!(
        groups[0]
            .frames
            .iter()
            .map(|frame| frame.url.clone())
            .collect::<Vec<_>>(),
        lights_of(&project, "laCL")
    );
    // The calibration is the one the project gives these lights: the flats of night A.
    let own = variant_plan.basis_of_set(0).groups.remove(0);
    let projects = project_basis
        .groups
        .iter()
        .find(|group| group.session.as_deref() == Some(NIGHT_A))
        .expect("night A");
    assert!(own.flat == projects.flat && own.dark == projects.dark && own.bias == projects.bias);
    assert_eq!(own.lights, projects.lights);
}

#[test]
fn a_variant_that_chooses_the_projects_sessions_changes_nothing() {
    let project = two_nights(&["CL"]);
    let same = session_variant("Same", true, [], sessions(&[NIGHT_A, NIGHT_B]));
    assert_eq!(
        plan_of(&same, &project).active_units().map(BTreeSet::len),
        Some(0)
    );
    let settings = settings_of(vec![project.variant_run(&same, BTreeMap::new())]);
    assert!(!StackingPipeline::variant_effects(&project.stacked_session(), &settings)[0].changes);
}

#[test]
fn a_filter_whose_light_groups_differ_is_a_deviation_and_one_whose_groups_are_the_projects_is_not()
{
    let project = ha_only_on_a();
    let only_a = session_variant("Only A", true, [], sessions(&[NIGHT_A]));
    let settings = settings_of(vec![project.variant_run(&only_a, BTreeMap::new())]);

    let effect = &StackingPipeline::variant_effects(&project.stacked_session(), &settings)[0];

    // CL lacks the groups of night B, so it is stacked again; Ha is the project's stack as it is.
    assert!(effect.changes && effect.without_lights.is_empty());
    assert_eq!(effect.filters, [Some("CL".to_string())]);
    let variant_plan = plan_of(&only_a, &project);
    assert_eq!(
        variant_plan
            .active_unit_indexes()
            .iter()
            .map(|&index| variant_plan.light_sets[index].filter.clone())
            .collect::<Vec<_>>(),
        [Some("CL".to_string())]
    );
    // The filter is named as the project names it, although night A has more than one filter and so has the variant.
    assert!(variant_plan.multiple_filters());
}

#[test]
fn a_filter_the_chosen_sessions_have_no_lights_of_gets_no_result_and_the_effect_says_so() {
    let project = ha_only_on_a();
    let only_b = session_variant("Only B", true, [], sessions(&[NIGHT_B]));
    let mut settings = settings_of(vec![project.variant_run(&only_b, BTreeMap::new())]);

    let effect = &StackingPipeline::variant_effects(&project.stacked_session(), &settings)[0];

    assert!(effect.changes);
    assert_eq!(effect.filters, [Some("CL".to_string())]);
    assert_eq!(effect.without_lights, [Some("Ha".to_string())]);
    // The variant has a single filter but keeps the name of it the project's other filter makes necessary.
    let variant_plan = plan_of(&only_b, &project);
    assert_eq!(
        variant_plan
            .light_sets
            .iter()
            .map(|set| set.filter.clone())
            .collect::<Vec<_>>(),
        [Some("CL".to_string())]
    );
    assert!(variant_plan.multiple_filters());
    let bases = StackingPipeline::stack_bases_of_variant(
        &project.stacked_session(),
        &StackingSettings::default(),
        &settings.variants[0],
    );
    assert!(bases.len() == 1 && bases[0].filter.as_deref() == Some("CL"));
    // Calibration only: the filters a variant has lights of are all the project's.
    let calibration_only = variant("Flats", [(flat_cl_of_a(), frames_of(Some(NIGHT_B), None))]);
    settings.variants = vec![project.variant_run(&calibration_only, BTreeMap::new())];
    assert!(
        StackingPipeline::variant_effects(&project.stacked_session(), &settings)[0]
            .without_lights
            .is_empty()
    );
}

#[test]
fn a_session_the_project_leaves_out_can_be_stacked_with_the_calibration_its_lights_would_take() {
    let mut project = two_nights(&["CL"]);
    project.set_session_excluded(NIGHT_B, true);
    let only_b = session_variant("Only B", true, [], sessions(&[NIGHT_B]));
    let both = session_variant("Both", true, [], sessions(&[NIGHT_A, NIGHT_B]));
    // The project stacks night A alone.
    let frames_in = |plan: &Plan| {
        plan.groups
            .iter()
            .map(|group| group.frames.len())
            .sum::<usize>()
    };
    assert_eq!(
        frames_in(&Plan::new(
            &project.stacked_session(),
            &StackingSettings::default()
        )),
        3
    );

    let variant_plan = plan_of(&only_b, &project);

    assert_eq!(
        variant_plan
            .active_groups()
            .iter()
            .flat_map(|group| group.frames.iter().map(|frame| frame.url.clone()))
            .collect::<Vec<_>>(),
        lights_of(&project, "lbCL")
    );
    let own = variant_plan.basis_of_set(0).groups.remove(0);
    let frames = |calibration: &stack_stacking::stack_basis::BasisCalibration| match calibration {
        stack_stacking::stack_basis::BasisCalibration::Frames(_, urls) => urls.clone(),
        other => panic!("expected frames, found {other:?}"),
    };
    let named = |prefix: &str, group: FrameGroup| -> Vec<PathBuf> {
        project
            .session
            .frames_of(group)
            .iter()
            .map(|frame| frame.url.clone())
            .filter(|url| {
                url.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with(prefix))
            })
            .collect()
    };
    assert_eq!(frames(&own.flat), named("fbCL", FrameGroup::Flats));
    assert_eq!(frames(&own.dark), named("db", FrameGroup::Darks));
    // Both nights: the lights of A are the project's group (shared), those of B come on top.
    let combined = plan_of(&both, &project);
    assert_eq!(
        combined
            .active_groups()
            .iter()
            .map(|group| group.frames.len())
            .sum::<usize>(),
        6
    );
    let keys = &combined
        .variant
        .as_ref()
        .expect("a variant plan")
        .variant_groups;
    assert!(
        keys.len() == 2
            || keys
                .iter()
                .any(|key| key.session.as_deref() == Some(NIGHT_B))
    );
    assert_eq!(combined.active_unit_indexes().len(), 1);
}

#[test]
fn a_session_id_that_left_the_project_is_ignored_by_a_plan_and_orphaned() {
    let project = two_nights(&["CL"]);
    let gone = "night-2020-01-01";
    let variant = session_variant("Only A", true, [], sessions(&[NIGHT_A, gone]));
    assert_eq!(
        plan_of(&variant, &project)
            .active_groups()
            .iter()
            .map(|group| group.session.clone())
            .collect::<Vec<_>>(),
        [Some(NIGHT_A.to_string())]
    );

    let current = matrix(&project);
    assert_eq!(variant.orphaned_sessions(&current), [gone]);
    assert!(variant.change_count(&current) == 1 && variant.summary(&current, None) == "1 change");
    assert_eq!(
        variant.clearing(&[], &[gone.to_string()]).light_sessions(),
        sessions(&[NIGHT_A]).as_ref()
    );
    // Nothing left of the choice: the project's own sessions again.
    assert_eq!(
        session_variant("V", false, [], sessions(&[gone]))
            .clearing(&[], &[gone.to_string()])
            .light_sessions(),
        None
    );
    assert!(
        session_variant("V", false, [], sessions(&[NIGHT_A]))
            .orphaned_sessions(&current)
            .is_empty()
    );
}

#[test]
fn the_sessions_the_dialog_offers_and_the_effective_choice() {
    let mut project = two_nights(&["CL"]);
    project.set_session_excluded(NIGHT_B, true);
    let rows = project.variant_session_rows();
    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        [NIGHT_A, NIGHT_B]
    );
    assert_eq!(
        rows.iter().map(|row| row.light_count).collect::<Vec<_>>(),
        [3, 3]
    );
    assert_eq!(
        rows.iter()
            .map(|row| row.is_excluded_in_project)
            .collect::<Vec<_>>(),
        [false, true]
    );
    assert_eq!(
        rows.iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        ["20 Apr 2026", "21 Apr 2026"]
    );

    let plain = StackVariant::new("V");
    assert_eq!(
        project.light_sessions_of(&plain),
        sessions(&[NIGHT_A]).unwrap()
    );
    // Ticking night B chooses both; ticking night A off as well leaves night B alone; going back to the project's sessions is no
    // choice.
    let both = project.variant_stacking(&plain, true, NIGHT_B);
    assert_eq!(
        both.light_sessions(),
        sessions(&[NIGHT_A, NIGHT_B]).as_ref()
    );
    let only_b = project.variant_stacking(&both, false, NIGHT_A);
    assert_eq!(only_b.light_sessions(), sessions(&[NIGHT_B]).as_ref());
    let with_a = project.variant_stacking(&only_b, true, NIGHT_A);
    assert_eq!(
        with_a.light_sessions(),
        sessions(&[NIGHT_A, NIGHT_B]).as_ref()
    );
    assert_eq!(
        project
            .variant_stacking(&with_a, false, NIGHT_B)
            .light_sessions(),
        None
    );
}
