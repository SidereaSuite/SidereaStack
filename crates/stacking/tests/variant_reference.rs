//! Swift cross-check of the stack queue file and the stack variants (SIDEREA-254): the cases `stacking.queue.file` and
//! `stacking.variant.plans` of the committed reference set (`AnalysisCases.swift`). The projects are built from real 10 x 10 FITS files,
//! added one at a time in the order the Swift fixture adds them; the views of the plans and of adopting a variant are compared as JSON.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use common::TempDir;
use serde_json::{Value, json};
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_reference::ReferenceSet;
use stack_stacking::pipeline_variants::VariantEffect;
use stack_stacking::stack_basis::{BasisCalibration, BasisGroup, StackBasis};
// Only the queue file test uses these, and it runs where paths are POSIX paths.
#[cfg(unix)]
use stack_stacking::stack_queue::{EntryStatus, StackQueue};
#[cfg(unix)]
use stack_stacking::stack_queue_file::StackQueueFile;
use stack_stacking::stack_variant::{
    StackVariant, StackVariantRun, Uuid, VariantChoice, VariantSlot,
};
use stack_stacking::{
    CaptureScope, FrameGroup, FrameProject, MasterChoice, MasterKind, MasterSlot, PremadeMasters,
    StackingPipeline, StackingSettings,
};

fn case(id: &str) -> stack_reference::Case {
    ReferenceSet::small()
        .expect("small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

// MARK: - The queue file

// The case holds the Swift app's POSIX paths (`/projects/a`, written as `\/projects\/a`); on Windows a queue standardizes them to
// a drive path, so the text differs by design.
#[cfg(unix)]
#[test]
fn the_queue_file_is_the_text_swift_writes_and_a_restart_makes_the_same_of_it() {
    let case = case("stacking.queue.file");
    let moment: i64 = 1_800_000_000;
    let id = |number: usize| Uuid::parse(&format!("0A1B2C3D-0000-4000-8000-{number:012}")).unwrap();
    let mut queue = StackQueue::default();
    for (index, name) in ["a", "b", "c", "d", "e", "f"].iter().enumerate() {
        let title = format!("Project “{name}” / ü");
        queue.add(
            &PathBuf::from(format!("/projects/{name}")),
            (index != 0).then_some(title.as_str()),
            (index % 2 == 0).then_some(36),
            moment + index as i64 * 60,
            id(index),
        );
    }
    let later = moment + 3600;
    queue.mark_running(&id(0), later);
    queue.mark_finished(
        &id(0),
        vec![
            "/projects/a/results/a.fits".to_string(),
            "/projects/a/results/a CL.fits".to_string(),
        ],
        vec!["Could not save “x”".to_string()],
        later,
    );
    queue.mark_running(&id(1), later);
    queue.mark_failed(&id(1), "boom / “quoted”", later);
    queue.mark_running(&id(2), later);
    queue.mark_cancelled(&id(2), later);
    queue.mark_running(&id(3), later);
    queue.set_progress(&id(3), 0.625, Some("Align".to_string()));
    queue.mark_failed(&id(5), "Not solved", later);

    let encoded = StackQueueFile::encode(&queue);
    let values = case.values.as_ref().unwrap();
    assert_eq!(encoded, values["encoded"].as_str().unwrap());

    let restored: Vec<&str> = StackQueueFile::decode(encoded.as_bytes())
        .entries()
        .iter()
        .map(|entry| match entry.status {
            EntryStatus::Waiting => "waiting",
            EntryStatus::Running { .. } => "running",
            EntryStatus::Finished { .. } => "finished",
            EntryStatus::Failed { .. } => "failed",
            EntryStatus::Cancelled => "cancelled",
        })
        .collect();
    assert_eq!(json!(restored), values["restored"]);
}

// MARK: - The fixture projects

const NIGHT_A: &str = "night-2026-04-20";
const NIGHT_B: &str = "night-2026-04-21";

struct Fixture {
    folder: TempDir,
    registry: ImageFormatRegistry,
}

#[derive(Clone)]
struct Frame {
    name: String,
    frame_type: FrameType,
    filter: Option<&'static str>,
    exposure: Option<f64>,
    date_obs: String,
}

fn frame(
    name: String,
    frame_type: FrameType,
    filter: Option<&'static str>,
    exposure: f64,
    date_obs: String,
) -> Frame {
    Frame {
        name,
        frame_type,
        filter,
        exposure: Some(exposure),
        date_obs,
    }
}

impl Fixture {
    fn new() -> Fixture {
        Fixture {
            folder: TempDir::new(),
            registry: ImageFormatRegistry::portable(),
        }
    }

    fn url(&self, frame: &Frame) -> PathBuf {
        let path = self.folder.path().join(format!("{}.fits", frame.name));
        if !path.exists() {
            let metadata = ImageMetadata {
                bayer_pattern: Some(BayerPattern::Rggb),
                exposure_time: frame.exposure,
                frame_type: Some(frame.frame_type),
                filter: frame.filter.map(str::to_string),
                date_obs: Some(frame.date_obs.clone()),
                ..ImageMetadata::default()
            };
            let image = ImageBuffer::filled(10, 10, 1, 0.1)
                .expect("an image")
                .with_metadata(metadata);
            FitsWriter.write(&image, &path).expect("a frame");
        }
        path
    }

    /// `StackingSession.add` of one file after the other, then the assignment to a night.
    fn add(&self, project: &mut FrameProject, frames: &[Frame], night: Option<&str>) {
        let mut added = BTreeSet::new();
        for frame in frames {
            let url = self.url(frame);
            let rejected = project
                .session
                .add(std::slice::from_ref(&url), &self.registry);
            assert!(rejected.is_empty(), "{rejected:?}");
            let stored = project
                .session
                .all_frames()
                .find(|stored| stored.url.file_name() == url.file_name())
                .expect("the frame was added")
                .url
                .clone();
            added.insert(stored);
        }
        if let Some(night) = night {
            project.assign(&added, &CaptureScope::session(night));
        }
    }

    fn two_nights(
        &self,
        filters: &[&'static str],
        ha_only_on_a: bool,
        night_c: bool,
    ) -> FrameProject {
        let mut project = FrameProject::new("Variants");
        for (tag, night, day) in [("a", NIGHT_A, "2026-04-20"), ("b", NIGHT_B, "2026-04-21")] {
            for filter in filters {
                let lights: Vec<Frame> = (0..3)
                    .map(|index| {
                        frame(
                            format!("l{tag}{filter}{index}"),
                            FrameType::Light,
                            Some(filter),
                            60.0,
                            format!("{day}T22:0{index}:00"),
                        )
                    })
                    .collect();
                self.add(&mut project, &lights, None);
                let flats: Vec<Frame> = (0..2)
                    .map(|index| {
                        frame(
                            format!("f{tag}{filter}{index}"),
                            FrameType::Flat,
                            Some(filter),
                            1.0,
                            format!("{day}T18:0{index}:00"),
                        )
                    })
                    .collect();
                self.add(&mut project, &flats, Some(night));
            }
            let darks: Vec<Frame> = (0..2)
                .map(|index| {
                    frame(
                        format!("d{tag}{index}"),
                        FrameType::Dark,
                        None,
                        60.0,
                        format!("{day}T10:0{index}:00"),
                    )
                })
                .collect();
            self.add(&mut project, &darks, Some(night));
            let bias: Vec<Frame> = (0..2)
                .map(|index| {
                    frame(
                        format!("b{tag}{index}"),
                        FrameType::Bias,
                        None,
                        0.0,
                        format!("{day}T10:3{index}:00"),
                    )
                })
                .collect();
            self.add(&mut project, &bias, Some(night));
        }
        if ha_only_on_a {
            let lights: Vec<Frame> = (0..3)
                .map(|index| {
                    frame(
                        format!("laHa{index}"),
                        FrameType::Light,
                        Some("Ha"),
                        60.0,
                        format!("2026-04-20T23:0{index}:00"),
                    )
                })
                .collect();
            self.add(&mut project, &lights, None);
            let flats: Vec<Frame> = (0..2)
                .map(|index| {
                    frame(
                        format!("faHa{index}"),
                        FrameType::Flat,
                        Some("Ha"),
                        1.0,
                        format!("2026-04-20T18:3{index}:00"),
                    )
                })
                .collect();
            self.add(&mut project, &flats, Some(NIGHT_A));
        }
        if night_c {
            let lights: Vec<Frame> = (0..3)
                .map(|index| {
                    frame(
                        format!("lcCL{index}"),
                        FrameType::Light,
                        Some("CL"),
                        60.0,
                        format!("2026-04-22T22:0{index}:00"),
                    )
                })
                .collect();
            self.add(&mut project, &lights, None);
        }
        project
    }

    fn shared_darks(&self) -> FrameProject {
        let mut project = self.two_nights(&["CL"], false, false);
        let darks: BTreeSet<PathBuf> = project
            .session
            .frames_of(FrameGroup::Darks)
            .iter()
            .map(|frame| frame.url.clone())
            .collect();
        project.use_night_of_capture(&darks);
        let long: Vec<Frame> = (0..2)
            .map(|index| {
                frame(
                    format!("longB{index}"),
                    FrameType::Dark,
                    None,
                    120.0,
                    format!("2026-04-21T11:0{index}:00"),
                )
            })
            .collect();
        self.add(&mut project, &long, Some(NIGHT_B));
        project
    }
}

// MARK: - The views

fn slot_view(kind: MasterKind, label: &Option<String>, session: &Option<String>) -> Value {
    json!({ "kind": kind.raw_value(), "label": label, "session": session })
}

fn variant_slot_view(slot: &VariantSlot) -> Value {
    slot_view(slot.kind, &slot.label, &slot.session)
}

fn master_slot_view(slot: &MasterSlot) -> Value {
    slot_view(slot.kind, &slot.label, &slot.session)
}

fn names(urls: &[PathBuf]) -> Vec<String> {
    urls.iter()
        .map(|url| url.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

fn calibration_view(calibration: &BasisCalibration) -> Value {
    match calibration {
        BasisCalibration::None => json!("none"),
        BasisCalibration::Frames(slot, urls) => {
            json!({ "frames": master_slot_view(slot), "files": names(urls) })
        }
        BasisCalibration::Premade(slot, url) => json!({
            "premade": master_slot_view(slot),
            "file": url.file_name().unwrap().to_string_lossy(),
        }),
    }
}

fn group_view(group: &BasisGroup) -> Value {
    json!({
        "session": group.session, "filter": group.filter, "exposure": group.exposure_label, "lights": names(&group.lights),
        "bias": calibration_view(&group.bias), "dark": calibration_view(&group.dark), "flat": calibration_view(&group.flat),
        "flatBias": calibration_view(&group.flat_bias), "darkBias": calibration_view(&group.dark_bias),
    })
}

fn bases_view(bases: &[StackBasis]) -> Value {
    Value::Array(
        bases
            .iter()
            .map(|basis| {
                json!({
                    "filter": basis.filter, "onlyFilter": basis.is_only_filter,
                    "groups": basis.groups.iter().map(group_view).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// The calibration of every group in the project's real plan, with the finished masters the project has accepted standing in as files.
fn planned_bases(project: &FrameProject) -> Vec<StackBasis> {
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
    StackingPipeline::stack_bases(&project.stacked_session(), &settings)
}

fn effect_view(effect: Option<&VariantEffect>) -> Value {
    match effect {
        None => Value::Null,
        Some(effect) => json!({
            "changes": effect.changes, "filters": effect.filters,
            "unmet": effect.unmet.iter().map(variant_slot_view).collect::<Vec<_>>(),
            "withoutLights": effect.without_lights,
        }),
    }
}

fn choice_text(choice: &MasterChoice) -> String {
    match choice {
        MasterChoice::Accepted(id) => format!("accepted:{id}"),
        MasterChoice::Declined => "declined".to_string(),
    }
}

struct Scenario {
    name: &'static str,
    project: FrameProject,
    variant: StackVariant,
    masters: BTreeMap<VariantSlot, PathBuf>,
}

fn frames_of(session: &str) -> VariantChoice {
    VariantChoice::Frames {
        session: Some(session.to_string()),
        label: None,
    }
}

#[test]
fn the_plans_effects_steps_and_adoptions_of_variants_match_swift() {
    let case = case("stacking.variant.plans");
    let fixture = Fixture::new();
    let variant_id = Uuid::parse("1A2B3C4D-0000-4000-8000-000000000001").unwrap();
    let flat_cl_of_a = VariantSlot::new(MasterKind::Flat, Some("CL"), Some(NIGHT_A));
    let dark_of_a = VariantSlot::new(MasterKind::Dark, Some("60"), Some(NIGHT_A));
    let bias_of_a = VariantSlot::new(MasterKind::Bias, None, Some(NIGHT_A));
    let variant = |choices: Vec<(VariantSlot, VariantChoice)>, sessions: Option<&[&str]>| {
        StackVariant::from_parts(
            variant_id.clone(),
            "Other night",
            true,
            choices,
            sessions.map(|ids| ids.iter().map(|id| id.to_string()).collect()),
        )
    };
    let two = |filters: &[&'static str]| fixture.two_nights(filters, false, false);

    let mut excluded_b = two(&["CL"]);
    excluded_b.set_session_excluded(NIGHT_B, true);
    let mut accepted_flat = two(&["CL"]);
    accepted_flat.master_choices.insert(
        MasterSlot::new(MasterKind::Flat, Some("CL"), Some(NIGHT_A)),
        MasterChoice::Accepted("lib-1".to_string()),
    );
    let mut accepted_dark = two(&["CL"]);
    accepted_dark.master_choices.insert(
        MasterSlot::new(MasterKind::Dark, Some("60"), Some(NIGHT_A)),
        MasterChoice::Accepted("lib-dark".to_string()),
    );
    let all_sessions_flat = VariantSlot::new(MasterKind::Flat, Some("CL"), None);
    let only = |ids: &'static [&'static str]| Some(ids);

    let scenario = |name, project, variant, masters| Scenario {
        name,
        project,
        variant,
        masters,
    };
    let none = BTreeMap::new;
    let scenarios = vec![
        scenario(
            "flat-from-b",
            two(&["CL"]),
            variant(vec![(flat_cl_of_a.clone(), frames_of(NIGHT_B))], None),
            none(),
        ),
        scenario(
            "dark-and-bias-from-b",
            two(&["CL"]),
            variant(
                vec![
                    (dark_of_a.clone(), frames_of(NIGHT_B)),
                    (bias_of_a.clone(), frames_of(NIGHT_B)),
                ],
                None,
            ),
            none(),
        ),
        scenario(
            "bare",
            two(&["CL"]),
            variant(
                vec![
                    (flat_cl_of_a.clone(), VariantChoice::None),
                    (dark_of_a.clone(), VariantChoice::None),
                    (bias_of_a.clone(), VariantChoice::None),
                ],
                None,
            ),
            none(),
        ),
        scenario(
            "master-flat",
            two(&["CL"]),
            variant(
                vec![(
                    flat_cl_of_a.clone(),
                    VariantChoice::Master("lib-1".to_string()),
                )],
                None,
            ),
            BTreeMap::from([(flat_cl_of_a.clone(), PathBuf::from("/masters/flat-cl.fits"))]),
        ),
        scenario(
            "all-sessions-cell",
            two(&["CL"]),
            variant(
                vec![
                    (all_sessions_flat, VariantChoice::None),
                    (flat_cl_of_a.clone(), frames_of(NIGHT_B)),
                ],
                None,
            ),
            none(),
        ),
        scenario(
            "no-change",
            two(&["CL"]),
            variant(vec![(flat_cl_of_a.clone(), frames_of(NIGHT_A))], None),
            none(),
        ),
        scenario(
            "nothing-found",
            two(&["CL"]),
            variant(
                vec![
                    (flat_cl_of_a.clone(), frames_of("night-2099-01-01")),
                    (
                        dark_of_a.clone(),
                        VariantChoice::Master("lib-gone".to_string()),
                    ),
                ],
                None,
            ),
            none(),
        ),
        scenario(
            "third-session",
            fixture.two_nights(&["CL"], false, true),
            variant(vec![(flat_cl_of_a.clone(), frames_of(NIGHT_B))], None),
            none(),
        ),
        scenario(
            "only-a",
            two(&["CL"]),
            variant(vec![], only(&[NIGHT_A])),
            none(),
        ),
        scenario(
            "both-nights",
            two(&["CL"]),
            variant(vec![], only(&[NIGHT_A, NIGHT_B])),
            none(),
        ),
        scenario(
            "only-b-left-out",
            excluded_b,
            variant(vec![], only(&[NIGHT_B])),
            none(),
        ),
        scenario(
            "only-a-ha",
            fixture.two_nights(&["CL"], true, false),
            variant(vec![], only(&[NIGHT_A])),
            none(),
        ),
        scenario(
            "only-b-ha",
            fixture.two_nights(&["CL"], true, false),
            variant(vec![], only(&[NIGHT_B])),
            none(),
        ),
        scenario(
            "a-without-flat",
            two(&["CL"]),
            variant(
                vec![(flat_cl_of_a.clone(), VariantChoice::None)],
                only(&[NIGHT_A]),
            ),
            none(),
        ),
        scenario(
            "a-with-flats-of-b",
            two(&["CL"]),
            variant(
                vec![(flat_cl_of_a.clone(), frames_of(NIGHT_B))],
                only(&[NIGHT_A]),
            ),
            none(),
        ),
        scenario(
            "accepted-flat",
            accepted_flat.clone(),
            variant(vec![(flat_cl_of_a.clone(), frames_of(NIGHT_B))], None),
            none(),
        ),
        scenario(
            "accepted-flat-none",
            accepted_flat,
            variant(vec![(flat_cl_of_a.clone(), VariantChoice::None)], None),
            none(),
        ),
        scenario(
            "accepted-dark-none",
            accepted_dark,
            variant(vec![(dark_of_a.clone(), VariantChoice::None)], None),
            none(),
        ),
        scenario(
            "dark-of-another-exposure",
            fixture.shared_darks(),
            variant(
                vec![(
                    dark_of_a.clone(),
                    VariantChoice::Frames {
                        session: Some(NIGHT_B.to_string()),
                        label: Some("120".to_string()),
                    },
                )],
                None,
            ),
            none(),
        ),
    ];

    let expected = case.values.as_ref().unwrap()["scenarios"]
        .as_array()
        .unwrap();
    assert_eq!(scenarios.len(), expected.len());
    for (scenario, expected) in scenarios.iter().zip(expected) {
        let name = scenario.name;
        assert_eq!(expected["name"], name);
        let project = &scenario.project;
        let run = StackVariantRun {
            variant: scenario.variant.clone(),
            masters: scenario.masters.clone(),
            session: None,
        };
        let bases = StackingPipeline::stack_bases_of_variant(
            &project.stacked_session(),
            &StackingSettings::default(),
            &run,
        );
        let settings = StackingSettings {
            variants: vec![run.clone()],
            ..StackingSettings::default()
        };
        let effects = StackingPipeline::variant_effects(&project.stacked_session(), &settings);
        let mut with_variant = project.clone();
        with_variant.variants = vec![scenario.variant.clone()];
        let result = with_variant.adopting(&scenario.variant);
        let adopted = &result.project;
        let rows = adopted.variant_session_rows();
        let mut excluded: Vec<String> = result
            .excluded
            .iter()
            .map(|url| url.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        excluded.sort();
        let actual = json!({
            "name": name,
            "bases": bases_view(&bases),
            "effect": effect_view(effects.first()),
            "steps": StackingPipeline::steps(&project.stacked_session(), &settings),
            "adoption": {
                "unadopted": result.unadopted.iter().map(variant_slot_view).collect::<Vec<_>>(),
                "excluded": excluded,
                "unadoptedSessions": result.unadopted_sessions,
                "flatOverrides": adopted.flat_overrides.iter().map(|key| json!({ "session": key.session, "filter": key.filter })).collect::<Vec<_>>(),
                "masterChoices": adopted.master_choices.iter().map(|(slot, choice)| json!({ "slot": master_slot_view(slot), "choice": choice_text(choice) })).collect::<Vec<_>>(),
                "excludedSessions": rows.iter().filter(|row| adopted.is_session_excluded(&row.id)).map(|row| row.id.clone()).collect::<Vec<_>>(),
                "variantsStack": adopted.variants.iter().map(|variant| variant.stacks).collect::<Vec<_>>(),
                "plan": bases_view(&planned_bases(adopted)),
            },
        });
        assert_eq!(&actual, expected, "scenario {name}");
    }
}
