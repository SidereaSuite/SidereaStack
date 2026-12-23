//! Swift: the plan, steps and adopting parts of `StackVariantTests` and `StackVariantAdoptionTests`, and the adopting parts of
//! `StackVariantSessionTests` (SIDEREA-254). Header-only projects, so the plan decides everything.

mod common;
mod results_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use results_support::{
    NIGHT_A, NIGHT_B, bias_of_a, dark_of_a, flat_cl_of_a, frame, two_nights, variant, variant_id,
};
use stack_core::FrameType;
use stack_stacking::PremadeMasters;
use stack_stacking::stack_basis::{BasisCalibration, BasisGroup};
use stack_stacking::stack_variant::{StackVariant, StackVariantRun, VariantChoice, VariantSlot};
use stack_stacking::{
    FlatOverrideKey, FrameGroup, FrameProject, MasterChoice, MasterKind, MasterSlot, StackBasis,
    StackingPipeline, StackingSettings,
};

fn frames_of(session: Option<&str>, label: Option<&str>) -> VariantChoice {
    VariantChoice::Frames {
        session: session.map(str::to_string),
        label: label.map(str::to_string),
    }
}

fn urls(prefix: &str, project: &FrameProject, group: FrameGroup) -> Vec<PathBuf> {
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
}

fn other_night(choices: impl IntoIterator<Item = (VariantSlot, VariantChoice)>) -> StackVariant {
    variant("Other night", choices)
}

/// The first stack of `variant` over `project`, or `None` when it changes nothing.
fn basis_of(
    variant: &StackVariant,
    project: &FrameProject,
    masters: BTreeMap<VariantSlot, PathBuf>,
) -> Option<StackBasis> {
    let run = StackVariantRun {
        variant: variant.clone(),
        masters,
        session: None,
    };
    StackingPipeline::stack_bases_of_variant(
        &project.stacked_session(),
        &StackingSettings::default(),
        &run,
    )
    .into_iter()
    .next()
}

fn plain_basis(project: &FrameProject) -> StackBasis {
    StackingPipeline::stack_bases(&project.stacked_session(), &StackingSettings::default())
        .remove(0)
}

fn group<'a>(basis: &'a StackBasis, session: &str) -> Option<&'a BasisGroup> {
    basis
        .groups
        .iter()
        .find(|group| group.session.as_deref() == Some(session))
}

fn frames_in(calibration: &BasisCalibration) -> &[PathBuf] {
    match calibration {
        BasisCalibration::Frames(_, urls) => urls,
        other => panic!("expected frames, found {other:?}"),
    }
}

fn session_of(calibration: &BasisCalibration) -> Option<String> {
    match calibration {
        BasisCalibration::Frames(slot, _) => slot.session.clone(),
        other => panic!("expected frames, found {other:?}"),
    }
}

// MARK: - StackVariantTests: what a variant calibrates the lights with

#[test]
fn a_flat_from_another_session_replaces_the_flat_of_that_session_only() {
    let project = two_nights(&["CL"]);
    let result = basis_of(
        &other_night([(flat_cl_of_a(), frames_of(Some(NIGHT_B), None))]),
        &project,
        BTreeMap::new(),
    )
    .expect("a stack");
    let a = group(&result, NIGHT_A).expect("night A");
    let b = group(&result, NIGHT_B).expect("night B");

    assert_eq!(
        frames_in(&a.flat),
        urls("fbCL", &project, FrameGroup::Flats)
    );
    assert_eq!(session_of(&a.flat).as_deref(), Some(NIGHT_B));
    // The dark and the bias stay the project's; the other night is not touched.
    let plain = plain_basis(&project);
    assert_eq!(a.dark, group(&plain, NIGHT_A).expect("night A").dark);
    assert_eq!(
        frames_in(&b.flat),
        urls("fbCL", &project, FrameGroup::Flats)
    );
}

#[test]
fn a_dark_and_a_bias_of_another_session_are_taken_the_same_way() {
    let project = two_nights(&["CL"]);
    let result = basis_of(
        &other_night([
            (dark_of_a(), frames_of(Some(NIGHT_B), None)),
            (bias_of_a(), frames_of(Some(NIGHT_B), None)),
        ]),
        &project,
        BTreeMap::new(),
    )
    .expect("a stack");
    let a = group(&result, NIGHT_A).expect("night A");

    assert_eq!(frames_in(&a.dark), urls("db", &project, FrameGroup::Darks));
    assert_eq!(session_of(&a.dark).as_deref(), Some(NIGHT_B));
    assert_eq!(frames_in(&a.bias), urls("bb", &project, FrameGroup::Bias));
    assert_eq!(session_of(&a.bias).as_deref(), Some(NIGHT_B));
    // The flat is the project's: the flats of night A.
    assert_eq!(
        frames_in(&a.flat),
        urls("faCL", &project, FrameGroup::Flats)
    );
}

#[test]
fn a_variant_can_run_without_a_flat_a_dark_or_a_bias() {
    let project = two_nights(&["CL"]);
    let result = basis_of(
        &other_night([
            (flat_cl_of_a(), VariantChoice::None),
            (dark_of_a(), VariantChoice::None),
            (bias_of_a(), VariantChoice::None),
        ]),
        &project,
        BTreeMap::new(),
    )
    .expect("a stack");
    let a = group(&result, NIGHT_A).expect("night A");
    assert!(
        a.flat == BasisCalibration::None
            && a.dark == BasisCalibration::None
            && a.bias == BasisCalibration::None
    );
    assert!(a.flat_bias == BasisCalibration::None && a.dark_bias == BasisCalibration::None);
    // Night B keeps its calibration.
    let b = group(&result, NIGHT_B).expect("night B");
    assert!(
        b.flat != BasisCalibration::None
            && b.dark != BasisCalibration::None
            && b.bias != BasisCalibration::None
    );
}

#[test]
fn a_finished_master_stands_in_for_the_frames_of_that_cell() {
    let project = two_nights(&["CL"]);
    let master = PathBuf::from("/masters/flat-cl.fits");
    let result = basis_of(
        &other_night([(flat_cl_of_a(), VariantChoice::Master("lib-1".to_string()))]),
        &project,
        BTreeMap::from([(flat_cl_of_a(), master.clone())]),
    )
    .expect("a stack");
    let a = group(&result, NIGHT_A).expect("night A");
    let BasisCalibration::Premade(_, file) = &a.flat else {
        panic!("expected the premade master");
    };
    assert_eq!(file, &master);
}

#[test]
fn the_cell_of_a_session_beats_the_cell_for_all_sessions() {
    let project = two_nights(&["CL"]);
    let all = VariantSlot::new(MasterKind::Flat, Some("CL"), None);
    let result = basis_of(
        &other_night([
            (all, VariantChoice::None),
            (flat_cl_of_a(), frames_of(Some(NIGHT_B), None)),
        ]),
        &project,
        BTreeMap::new(),
    )
    .expect("a stack");
    // Night A takes its own cell, night B the one for all sessions.
    assert_ne!(
        group(&result, NIGHT_A).unwrap().flat,
        BasisCalibration::None
    );
    assert_eq!(
        group(&result, NIGHT_B).unwrap().flat,
        BasisCalibration::None
    );
}

#[test]
fn the_filters_of_a_cell_are_compared_ignoring_case() {
    let project = two_nights(&["CL"]);
    let result = basis_of(
        &other_night([(
            VariantSlot::new(MasterKind::Flat, Some("cl"), Some(NIGHT_A)),
            VariantChoice::None,
        )]),
        &project,
        BTreeMap::new(),
    )
    .expect("a stack");
    assert_eq!(
        group(&result, NIGHT_A).unwrap().flat,
        BasisCalibration::None
    );
}

// MARK: - Which variants a run stacks

fn settings_with(variants: Vec<StackVariantRun>) -> StackingSettings {
    StackingSettings {
        variants,
        ..StackingSettings::default()
    }
}

fn run_of(variant: StackVariant) -> StackVariantRun {
    StackVariantRun::new(variant)
}

#[test]
fn a_variant_that_changes_nothing_adds_no_steps_and_no_result() {
    let project = two_nights(&["CL"]);
    let session = project.stacked_session();
    let plain = StackingSettings::default();
    let steps = StackingPipeline::steps(&session, &plain);

    // No cell at all, and a cell that names what the project assigns anyway.
    let same = run_of(variant(
        "Same",
        [(flat_cl_of_a(), frames_of(Some(NIGHT_A), None))],
    ));
    let empty = run_of(variant("Empty", []));
    let settings = settings_with(vec![same.clone(), empty]);

    assert_eq!(StackingPipeline::steps(&session, &settings), steps);
    assert_eq!(
        StackingPipeline::variant_effects(&session, &settings)
            .iter()
            .map(|effect| effect.changes)
            .collect::<Vec<_>>(),
        [false, false]
    );
    assert!(StackingPipeline::stack_bases_of_variant(&session, &plain, &same).is_empty());
}

#[test]
fn a_cell_that_finds_nothing_is_reported_and_leaves_the_projects_calibration() {
    let project = two_nights(&["CL"]);
    let settings = settings_with(vec![run_of(variant(
        "Gone",
        [
            (flat_cl_of_a(), frames_of(Some("night-2099-01-01"), None)),
            (dark_of_a(), VariantChoice::Master("lib-gone".to_string())),
        ],
    ))]);

    let effect = &StackingPipeline::variant_effects(&project.stacked_session(), &settings)[0];
    assert!(!effect.changes);
    assert_eq!(
        effect.unmet.iter().cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from([flat_cl_of_a(), dark_of_a()])
    );
}

#[test]
fn the_effect_names_the_filters_the_variant_changes() {
    let project = two_nights(&["CL", "DB"]);
    let settings = settings_with(vec![run_of(variant(
        "Flats",
        [(flat_cl_of_a(), frames_of(Some(NIGHT_B), None))],
    ))]);

    let effect = &StackingPipeline::variant_effects(&project.stacked_session(), &settings)[0];
    assert!(effect.changes && effect.unmet.is_empty());
    assert_eq!(effect.filters, [Some("CL".to_string())]);
}

// MARK: - Steps and their folders

#[test]
fn a_variants_steps_carry_its_tag_and_the_projects_shared_steps_are_not_repeated() {
    let project = two_nights(&["CL"]);
    let changing = variant(
        "Night B flats",
        [(flat_cl_of_a(), frames_of(Some(NIGHT_B), None))],
    );
    let settings = settings_with(vec![run_of(changing)]);
    let session = project.stacked_session();

    let plain = StackingPipeline::steps(&session, &StackingSettings::default());
    let all = StackingPipeline::steps(&session, &settings);
    assert_eq!(all[..plain.len()], plain[..]);
    let extra = &all[plain.len()..];
    // The calibration of night A, debayer, align, trail removal (6 lights) and integrate of the filter; the master flat of night B
    // is the project's.
    assert_eq!(extra.len(), 5, "{extra:?}");
    assert!(extra.iter().all(|name| name.ends_with("Night B flats")));
    assert!(extra[0].starts_with("Calibrate Lights") && extra[4].starts_with("Integrate"));
    assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len());
}

#[test]
fn only_the_filters_the_variant_changes_run_again() {
    let project = two_nights(&["CL", "DB"]);
    let settings = settings_with(vec![run_of(variant(
        "Flats",
        [(flat_cl_of_a(), frames_of(Some(NIGHT_B), None))],
    ))]);

    let extra: Vec<String> = StackingPipeline::steps(&project.stacked_session(), &settings)
        .into_iter()
        .filter(|name| name.ends_with("Flats"))
        .collect();
    assert!(
        extra.len() == 5 && extra.iter().all(|name| name.contains("CL")),
        "{extra:?}"
    );
}

#[test]
fn the_disk_space_estimate_counts_the_steps_and_the_results_of_a_variant() {
    let project = two_nights(&["CL"]);
    let session = project.stacked_session();
    let plain = StackingPipeline::space_plan(&session, &StackingSettings::default());
    let settings = settings_with(vec![run_of(variant(
        "Flats",
        [(flat_cl_of_a(), frames_of(Some(NIGHT_B), None))],
    ))]);
    let with_variant = StackingPipeline::space_plan(&session, &settings);

    // The calibration of night A, debayer, align and trail removal of the filter are new; the result of the variant is one more image.
    assert_eq!(with_variant.steps.len(), plain.steps.len() + 4);
    let ids: BTreeSet<_> = with_variant.steps.iter().map(|step| &step.id).collect();
    assert_eq!(ids.len(), with_variant.steps.len());
    // One more result: a 10 x 10 light debayered to RGB in Float32 is 10 x 10 x 3 x 4 = 1200 bytes, as is the project's own result.
    assert_eq!(plain.final_bytes, 1200);
    assert_eq!(with_variant.final_bytes - plain.final_bytes, 1200);
    assert_eq!(with_variant.steps[..plain.steps.len()], plain.steps[..]);
}

#[test]
fn a_variant_can_take_the_darks_of_all_sessions_by_the_exposure_label_and_only_that_group_deviates()
{
    let mut project = two_nights(&["CL"]);
    for index in 0..2 {
        project.session.restore(
            frame(
                &format!("dall{index}"),
                FrameType::Dark,
                None,
                Some(60.0),
                Some(&format!("2026-04-19T10:0{index}:00")),
            ),
            FrameGroup::Darks,
        );
    }
    let adopted = variant("Shared darks", [(dark_of_a(), frames_of(None, Some("60")))]);
    project.variants = vec![adopted.clone()];

    let variant_basis = basis_of(&adopted, &project, BTreeMap::new()).expect("a stack");

    // Night A takes the dark set that is assigned to no session; night B keeps its own, and the variant only makes a stack for this
    // filter.
    assert_eq!(
        frames_in(&group(&variant_basis, NIGHT_A).unwrap().dark),
        urls("dall", &project, FrameGroup::Darks)
    );
    assert_eq!(
        frames_in(&group(&variant_basis, NIGHT_B).unwrap().dark),
        urls("db", &project, FrameGroup::Darks)
    );
    let plan = stack_stacking::pipeline_plan::Plan::new(
        &project.stacked_session(),
        &StackingSettings::default(),
    );
    let variant_plan = stack_stacking::pipeline_plan::Plan::for_variant(
        &project.stacked_session(),
        &StackingSettings::default(),
        &run_of(adopted),
        &plan,
    );
    let keys: Vec<Option<String>> = variant_plan
        .variant
        .as_ref()
        .expect("a variant plan")
        .variant_groups
        .iter()
        .map(|key| key.session.clone())
        .collect();
    assert_eq!(keys, [Some(NIGHT_A.to_string())]);
}

// MARK: - Adopting

#[test]
fn adopting_a_flat_from_another_session_gives_the_project_that_assignment() {
    let mut project = two_nights(&["CL"]);
    let adopted = variant(
        "Night B flats",
        [(flat_cl_of_a(), frames_of(Some(NIGHT_B), None))],
    );
    project.variants = vec![adopted.clone(), variant("Other", [])];
    let wanted = basis_of(&adopted, &project, BTreeMap::new()).expect("a stack");

    let result = project.adopting(&adopted);

    assert!(result.unadopted.is_empty());
    assert!(
        result.project.variants.len() == 2 && result.project.variants.iter().all(|v| !v.stacks)
    );
    // The project's own stack now calibrates the lights of night A with the flats of night B, as the variant did.
    let now = plain_basis(&result.project);
    assert_eq!(
        frames_in(&group(&now, NIGHT_A).unwrap().flat),
        frames_in(&group(&wanted, NIGHT_A).unwrap().flat)
    );
    // Night B keeps the flats it had (their set now also names night A, so only the frames are compared).
    assert_eq!(
        frames_in(&group(&now, NIGHT_B).unwrap().flat),
        urls("fbCL", &project, FrameGroup::Flats)
    );
    // The variant keeps its choices; only its switch went off, and the original project is untouched.
    assert_eq!(result.project.variants[0].choices(), adopted.choices());
    assert!(project.variants.iter().all(|v| v.stacks));
}

#[test]
fn adopting_a_finished_master_accepts_it_for_the_slot_the_lights_take() {
    let mut project = two_nights(&["CL"]);
    let adopted = variant(
        "Library flat",
        [(flat_cl_of_a(), VariantChoice::Master("lib-1".to_string()))],
    );
    project.variants = vec![adopted.clone()];
    let slot = MasterSlot::new(MasterKind::Flat, Some("CL"), Some(NIGHT_A));

    let result = project.adopting(&adopted);

    assert_eq!(
        result.project.master_choices.get(&slot),
        Some(&MasterChoice::Accepted("lib-1".to_string()))
    );
    assert!(result.unadopted.is_empty());
}

#[test]
fn adopting_no_flat_lets_the_lights_run_without_one_but_a_dark_or_bias_cannot_be_adopted_as_none() {
    let mut project = two_nights(&["CL"]);
    let adopted = variant(
        "Bare",
        [
            (flat_cl_of_a(), VariantChoice::None),
            (dark_of_a(), VariantChoice::None),
            (bias_of_a(), VariantChoice::None),
        ],
    );
    project.variants = vec![adopted.clone()];

    let result = project.adopting(&adopted);

    assert_eq!(
        result.project.flat_overrides,
        BTreeSet::from([FlatOverrideKey::new(NIGHT_A, Some("CL"))])
    );
    // The project has no setting for lights without dark or bias; those cells are left as they were, and named.
    assert_eq!(
        result.unadopted.iter().cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from([dark_of_a(), bias_of_a()])
    );
    let now = plain_basis(&result.project);
    assert_eq!(group(&now, NIGHT_A).unwrap().flat, BasisCalibration::None);
}

#[test]
fn the_variant_of_the_helper_has_the_fixed_id() {
    // The helper's id is the one `StackVariantTests.variant(_:_:)` uses; the steps' tag ("v1a2b3c4d") is made of it.
    assert_eq!(variant("Any", []).tag(), "v1a2b3c4d");
    assert_eq!(variant("Any", []).id, variant_id());
}

// MARK: - StackVariantAdoptionTests

const NIGHT_C: &str = "night-2026-04-22";

/// The calibration of every group in the project's real plan, with the finished masters the project has accepted standing in as files.
fn planned(project: &FrameProject) -> StackBasis {
    let mut files: BTreeMap<MasterSlot, PathBuf> = BTreeMap::new();
    for slot in project.master_slots() {
        if let Some(MasterChoice::Accepted(id)) = project.master_choice(&slot) {
            files.insert(slot, PathBuf::from(format!("/masters/{id}.fits")));
        }
    }
    let settings = StackingSettings {
        premade_masters: PremadeMasters::new(files),
        ..StackingSettings::default()
    };
    StackingPipeline::stack_bases(&project.stacked_session(), &settings).remove(0)
}

fn add_night_c(project: &mut FrameProject) {
    for index in 0..3 {
        project.session.restore(
            frame(
                &format!("lcCL{index}"),
                FrameType::Light,
                Some("CL"),
                Some(60.0),
                Some(&format!("2026-04-22T22:0{index}:00")),
            ),
            FrameGroup::Lights,
        );
    }
}

fn set_of(urls: Vec<PathBuf>) -> BTreeSet<PathBuf> {
    urls.into_iter().collect()
}

#[test]
fn a_third_session_without_frames_of_its_own_does_not_pick_up_the_frames_the_adopting_session_gives_up()
 {
    let mut project = two_nights(&["CL"]);
    add_night_c(&mut project);
    let adopted = variant(
        "Night B flats",
        [(flat_cl_of_a(), frames_of(Some(NIGHT_B), None))],
    );
    project.variants = vec![adopted.clone()];
    let before = planned(&project);

    let result = project.adopting(&adopted);

    let after = planned(&result.project);
    // Night C had no flat before and has none now: the flats night A gave up are not All Sessions' flats.
    assert_eq!(
        group(&before, NIGHT_C).unwrap().flat,
        BasisCalibration::None
    );
    assert_eq!(group(&after, NIGHT_C), group(&before, NIGHT_C));
    // Night B keeps the flats it had (their set now also names night A, so only the frames are compared).
    assert_eq!(
        frames_in(&group(&after, NIGHT_B).unwrap().flat),
        urls("fbCL", &project, FrameGroup::Flats)
    );
    // Night A takes the flats of night B, as the variant says.
    assert_eq!(
        frames_in(&group(&after, NIGHT_A).unwrap().flat),
        urls("fbCL", &project, FrameGroup::Flats)
    );
    assert!(result.unadopted.is_empty());
    assert_eq!(
        set_of(result.excluded),
        set_of(urls("faCL", &project, FrameGroup::Flats))
    );
}

#[test]
fn a_dark_of_another_exposure_time_loses_against_the_dark_of_all_sessions_that_fits_and_is_said_so()
{
    let mut project = two_nights(&["CL"]);
    // The darks of both nights go to All Sessions (they fit the 60 s lights); night B also has 120 s darks of its own.
    let mut shared = urls("da", &project, FrameGroup::Darks);
    shared.extend(urls("db", &project, FrameGroup::Darks));
    project.use_night_of_capture(&set_of(shared));
    for index in 0..2 {
        project.session.restore(
            frame(
                &format!("longB{index}"),
                FrameType::Dark,
                None,
                Some(120.0),
                Some(&format!("2026-04-21T11:0{index}:00")),
            ),
            FrameGroup::Darks,
        );
    }
    project.assign(
        &set_of(urls("longB", &project, FrameGroup::Darks)),
        &stack_stacking::CaptureScope::session(NIGHT_B),
    );
    let adopted = variant(
        "Long dark",
        [(dark_of_a(), frames_of(Some(NIGHT_B), Some("120")))],
    );
    project.variants = vec![adopted.clone()];
    let before = planned(&project);

    let result = project.adopting(&adopted);

    // The 60 s dark of All Sessions fits the lights better than a 120 s dark, whoever it is assigned to: the project cannot express it.
    assert_eq!(result.unadopted, [dark_of_a()]);
    assert_eq!(planned(&result.project), before);
}

#[test]
fn a_slot_with_an_accepted_master_declines_it_so_that_the_adopted_frames_are_used() {
    let mut project = two_nights(&["CL"]);
    let slot = MasterSlot::new(MasterKind::Flat, Some("CL"), Some(NIGHT_A));
    project
        .master_choices
        .insert(slot.clone(), MasterChoice::Accepted("lib-1".to_string()));
    let adopted = variant(
        "Night B flats",
        [(flat_cl_of_a(), frames_of(Some(NIGHT_B), None))],
    );
    project.variants = vec![adopted.clone()];

    let result = project.adopting(&adopted);

    assert_eq!(
        result.project.master_choice(&slot),
        Some(MasterChoice::Declined)
    );
    assert_eq!(
        frames_in(&group(&planned(&result.project), NIGHT_A).unwrap().flat),
        urls("fbCL", &project, FrameGroup::Flats)
    );
    assert!(result.unadopted.is_empty());
}

#[test]
fn no_flat_declines_the_accepted_flat_master_too() {
    let mut project = two_nights(&["CL"]);
    let slot = MasterSlot::new(MasterKind::Flat, Some("CL"), Some(NIGHT_A));
    project
        .master_choices
        .insert(slot.clone(), MasterChoice::Accepted("lib-1".to_string()));
    let adopted = variant("Bare", [(flat_cl_of_a(), VariantChoice::None)]);
    project.variants = vec![adopted.clone()];

    let result = project.adopting(&adopted);

    assert_eq!(
        result.project.master_choice(&slot),
        Some(MasterChoice::Declined)
    );
    assert_eq!(
        group(&planned(&result.project), NIGHT_A).unwrap().flat,
        BasisCalibration::None
    );
    assert!(result.unadopted.is_empty());
}

#[test]
fn a_dark_none_where_a_master_is_accepted_cannot_be_adopted_and_changes_nothing() {
    let mut project = two_nights(&["CL"]);
    let slot = MasterSlot::new(MasterKind::Dark, Some("60"), Some(NIGHT_A));
    project
        .master_choices
        .insert(slot.clone(), MasterChoice::Accepted("lib-dark".to_string()));
    let adopted = variant("No dark", [(dark_of_a(), VariantChoice::None)]);
    project.variants = vec![adopted.clone()];
    let before = planned(&project);

    let result = project.adopting(&adopted);

    assert_eq!(result.unadopted, [dark_of_a()]);
    assert_eq!(planned(&result.project), before);
    assert_eq!(
        result.project.master_choice(&slot),
        Some(MasterChoice::Accepted("lib-dark".to_string()))
    );
}

// MARK: - StackVariantSessionTests (per session variants and adopting sessions)

fn sessions_variant(
    name: &str,
    stacks: bool,
    choices: impl IntoIterator<Item = (VariantSlot, VariantChoice)>,
    light_sessions: &[&str],
) -> StackVariant {
    StackVariant::from_parts(
        stack_stacking::stack_variant::Uuid::generate(),
        name,
        stacks,
        choices,
        Some(light_sessions.iter().map(|id| id.to_string()).collect()),
    )
}

#[test]
fn one_variant_per_session_is_made_for_every_session_with_lights_the_excluded_ones_too() {
    let mut project = two_nights(&["CL"]);
    project.set_session_excluded(NIGHT_B, true);
    project.add_session("Empty session", None);

    let added = project.add_variants_per_session();

    assert_eq!(
        added
            .iter()
            .map(|variant| variant.name.as_str())
            .collect::<Vec<_>>(),
        ["Only 20 Apr 2026", "Only 21 Apr 2026"]
    );
    assert!(added.iter().all(|variant| variant.stacks));
    assert_eq!(
        added
            .iter()
            .map(|variant| variant.light_sessions().cloned())
            .collect::<Vec<_>>(),
        [
            Some(BTreeSet::from([NIGHT_A.to_string()])),
            Some(BTreeSet::from([NIGHT_B.to_string()]))
        ]
    );
    assert!(project.variants == added && added.iter().all(|variant| variant.choices().is_empty()));
    // The project's own stack stays the combined stack of what it stacks; nothing of it changed.
    assert!(project.is_session_excluded(NIGHT_B) && !project.is_session_excluded(NIGHT_A));
}

#[test]
fn a_name_that_is_taken_gets_the_next_number_when_the_button_is_used_again() {
    let mut project = two_nights(&["CL"]);
    project.variants = vec![StackVariant::new("Only 20 Apr 2026")];

    let first = project.add_variants_per_session();
    let second = project.add_variants_per_session();

    let names = |variants: &[StackVariant]| -> Vec<String> {
        variants
            .iter()
            .map(|variant| variant.name.clone())
            .collect()
    };
    assert_eq!(names(&first), ["Only 20 Apr 2026 2", "Only 21 Apr 2026"]);
    assert_eq!(names(&second), ["Only 20 Apr 2026 3", "Only 21 Apr 2026 2"]);
    let unique_names: BTreeSet<_> = project.variants.iter().map(|v| v.name.clone()).collect();
    assert_eq!(unique_names.len(), project.variants.len());
    let unique_ids: BTreeSet<_> = project.variants.iter().map(|v| v.id.clone()).collect();
    assert_eq!(unique_ids.len(), project.variants.len());
}

#[test]
fn a_project_without_lights_gets_no_variant_per_session() {
    let mut project = FrameProject::new("Empty");
    assert!(project.add_variants_per_session().is_empty() && project.variants.is_empty());
}

fn calibration_frames(calibration: &BasisCalibration) -> Vec<PathBuf> {
    match calibration {
        BasisCalibration::Frames(_, urls) => urls.clone(),
        _ => Vec::new(),
    }
}

#[test]
fn adopting_a_variant_of_one_session_removes_the_other_sessions_from_the_stack() {
    let mut project = two_nights(&["CL"]);
    let only_a = sessions_variant("Only A", true, [], &[NIGHT_A]);
    project.variants = vec![
        only_a.clone(),
        StackVariant::from_parts(
            stack_stacking::stack_variant::Uuid::generate(),
            "Other",
            true,
            [],
            None,
        ),
    ];

    let result = project.adopting(&only_a);

    assert!(result.unadopted.is_empty() && result.unadopted_sessions.is_empty());
    assert!(
        result.project.is_session_excluded(NIGHT_B) && !result.project.is_session_excluded(NIGHT_A)
    );
    assert!(
        result
            .project
            .variants
            .iter()
            .all(|variant| !variant.stacks)
    );
    // The project's plan now stacks the variant's lights with the variant's calibration.
    let now = plain_basis(&result.project);
    let wanted = StackingPipeline::stack_bases_of_variant(
        &project.stacked_session(),
        &StackingSettings::default(),
        &project.variant_run(&only_a, BTreeMap::new()),
    )
    .remove(0);
    assert_eq!(
        now.groups
            .iter()
            .map(|group| group.lights.clone())
            .collect::<Vec<_>>(),
        wanted
            .groups
            .iter()
            .map(|group| group.lights.clone())
            .collect::<Vec<_>>()
    );
    // The same frames calibrate them (the slots differ: night A is the only session now, so it is no session of its own).
    let frames = |group: &BasisGroup| {
        [
            calibration_frames(&group.flat),
            calibration_frames(&group.dark),
            calibration_frames(&group.bias),
        ]
    };
    assert_eq!(
        now.groups.iter().map(frames).collect::<Vec<_>>(),
        wanted.groups.iter().map(frames).collect::<Vec<_>>()
    );
    assert!(!calibration_frames(&now.groups[0].flat).is_empty());
    // The original is untouched and the frames themselves are not excluded one by one.
    assert!(!project.is_session_excluded(NIGHT_B));
}

#[test]
fn adopting_a_variant_that_chooses_a_session_the_project_leaves_out_puts_it_back() {
    let mut project = two_nights(&["CL"]);
    project.set_session_excluded(NIGHT_B, true);
    let both = sessions_variant("Both", true, [], &[NIGHT_A, NIGHT_B]);
    project.variants = vec![both.clone()];

    let result = project.adopting(&both);

    assert!(result.unadopted_sessions.is_empty());
    assert!(
        !result.project.is_session_excluded(NIGHT_B)
            && !result.project.is_session_excluded(NIGHT_A)
    );
    let lights = |project: &FrameProject| {
        stack_stacking::pipeline_plan::Plan::new(
            &project.stacked_session(),
            &StackingSettings::default(),
        )
        .groups
    };
    assert_eq!(
        lights(&result.project)
            .iter()
            .map(|group| group.frames.len())
            .sum::<usize>(),
        6
    );

    // Swapping the nights: night B goes in, night A out.
    let only_b = sessions_variant("Only B", true, [], &[NIGHT_B]);
    let swapped = project.adopting(&only_b);
    assert!(
        swapped.project.is_session_excluded(NIGHT_A)
            && !swapped.project.is_session_excluded(NIGHT_B)
    );
    assert_eq!(
        lights(&swapped.project)
            .iter()
            .map(|group| group.session.clone())
            .collect::<Vec<_>>(),
        [None]
    );
}

#[test]
fn the_sessions_and_the_cells_of_a_variant_are_adopted_together() {
    let project = two_nights(&["CL"]);
    // Night A without a flat: the cell of night A, while the project still tells its two nights apart.
    let mixed = sessions_variant(
        "A without flat",
        true,
        [(flat_cl_of_a(), VariantChoice::None)],
        &[NIGHT_A],
    );

    let result = project.adopting(&mixed);

    assert!(result.unadopted.is_empty() && result.unadopted_sessions.is_empty());
    assert!(result.project.is_session_excluded(NIGHT_B));
    // One session is left, so the project tells no sessions apart any more; the lights of night A still run without the flat.
    let now = plain_basis(&result.project);
    let wanted = StackingPipeline::stack_bases_of_variant(
        &project.stacked_session(),
        &StackingSettings::default(),
        &project.variant_run(&mixed, BTreeMap::new()),
    )
    .remove(0);
    assert!(now.groups.len() == 1 && wanted.groups.len() == 1);
    assert!(
        now.groups[0].flat == BasisCalibration::None
            && wanted.groups[0].flat == BasisCalibration::None
    );
    assert_eq!(now.groups[0].lights, wanted.groups[0].lights);
    assert!(
        matches!(now.groups[0].dark, BasisCalibration::Frames(..)),
        "the dark of night A stays"
    );
}

#[test]
fn a_cell_that_needs_the_session_of_the_lights_is_not_adopted_once_only_one_session_is_left() {
    let project = two_nights(&["CL"]);
    // The flats of night B for night A cannot be assigned to a session that is the only one: the project would merge both nights' flats.
    let mixed = sessions_variant(
        "A with flats of B",
        true,
        [(flat_cl_of_a(), frames_of(Some(NIGHT_B), None))],
        &[NIGHT_A],
    );

    let result = project.adopting(&mixed);

    assert!(result.unadopted == [flat_cl_of_a()] && result.unadopted_sessions.is_empty());
    assert!(result.project.is_session_excluded(NIGHT_B));
    let now = plain_basis(&result.project);
    assert_eq!(
        frames_in(&now.groups[0].flat),
        urls("faCL", &project, FrameGroup::Flats)
    );
}
