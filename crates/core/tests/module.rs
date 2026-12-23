//! Port of `ModuleRegistryTests` (CoreTests.swift), `ChannelLinking`, the workflow step of a category and the JSON the front
//! end lists the modules with (SIDEREA-236).

use serde_json::json;
use stack_core::{
    ChannelLinking, DuplicateModuleId, ImageBuffer, ModuleCategory, ModuleError, ModuleInfo,
    ModuleRegistry, ParameterDescriptor, ParameterValue, ParameterValues, ProcessingModule,
    ToneCurveSet, WorkflowStep,
};

struct Stub {
    id: &'static str,
    category: ModuleCategory,
    parameters: Vec<ParameterDescriptor>,
}

impl Stub {
    fn new(id: &'static str) -> Stub {
        Stub {
            id,
            category: ModuleCategory::Intensity,
            parameters: Vec::new(),
        }
    }
}

impl ProcessingModule for Stub {
    fn id(&self) -> &str {
        self.id
    }
    fn name(&self) -> &str {
        "Stub"
    }
    fn category(&self) -> ModuleCategory {
        self.category
    }
    fn icon(&self) -> &str {
        "invert"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }
    fn apply(&self, image: &ImageBuffer, _: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
        Ok(image.clone())
    }
}

fn registry(ids: &[&'static str]) -> ModuleRegistry {
    let modules = ids
        .iter()
        .map(|id| Box::new(Stub::new(id)) as Box<dyn ProcessingModule>)
        .collect();
    ModuleRegistry::new(modules).expect("unique ids")
}

#[test]
fn finds_modules_by_id() {
    let registry = registry(&["a", "b"]);
    assert_eq!(registry.module("b").map(|module| module.id()), Some("b"));
    assert!(registry.module("missing").is_none());
}

#[test]
fn groups_modules_by_category_in_registration_order() {
    let registry = registry(&["a", "b"]);
    let ids: Vec<&str> = registry
        .modules_in(ModuleCategory::Intensity)
        .map(|module| module.id())
        .collect();
    assert_eq!(ids, ["a", "b"]);
    assert_eq!(registry.modules_in(ModuleCategory::Color).count(), 0);
}

#[test]
fn refuses_two_modules_with_the_same_id() {
    let modules: Vec<Box<dyn ProcessingModule>> = vec![
        Box::new(Stub::new("a")),
        Box::new(Stub::new("b")),
        Box::new(Stub::new("a")),
    ];
    assert_eq!(
        ModuleRegistry::new(modules).err(),
        Some(DuplicateModuleId("a".to_string()))
    );
}

#[test]
fn a_category_without_a_step_of_its_own_goes_to_the_step_that_lists_it() {
    for (category, step) in [
        (ModuleCategory::Calibration, WorkflowStep::Linear),
        (ModuleCategory::Geometry, WorkflowStep::Linear),
        (ModuleCategory::Intensity, WorkflowStep::Stretch),
        (ModuleCategory::Color, WorkflowStep::Finish),
        (ModuleCategory::Detail, WorkflowStep::Finish),
    ] {
        assert_eq!(category.workflow_step(), step, "{category:?}");
    }
}

#[test]
fn a_module_defaults_to_the_step_of_its_category_and_geometry_has_no_mask() {
    let mut module = Stub::new("a");
    assert_eq!(module.workflow_step(), WorkflowStep::Stretch);
    assert!(module.supports_mask());
    module.category = ModuleCategory::Geometry;
    assert_eq!(module.workflow_step(), WorkflowStep::Linear);
    assert!(!module.supports_mask());
}

#[test]
fn only_a_transfer_curve_or_a_curve_parameter_gives_a_module_its_own_window() {
    let mut module = Stub::new("a");
    assert!(!module.has_own_window());
    module.parameters = vec![ParameterDescriptor::curve(
        "curves",
        "Curves",
        ToneCurveSet::start(),
        None,
    )];
    assert!(module.has_own_window());
}

#[test]
fn only_a_color_image_with_the_separate_choice_uses_separate_values() {
    let mut values = ParameterValues::new();
    // A value set that does not carry the choice at all reads as linked.
    assert!(!ChannelLinking::uses_separate_values(&values, 3));
    values.set(
        ChannelLinking::PARAMETER_ID,
        ParameterValue::Choice(ChannelLinking::LINKED.to_string()),
    );
    assert!(!ChannelLinking::uses_separate_values(&values, 3));
    values.set(
        ChannelLinking::PARAMETER_ID,
        ParameterValue::Choice(ChannelLinking::SEPARATE.to_string()),
    );
    assert!(ChannelLinking::uses_separate_values(&values, 3));
    // A mono image has no channels to separate.
    assert!(!ChannelLinking::uses_separate_values(&values, 1));
}

#[test]
fn the_front_end_gets_every_module_as_json() {
    let mut module = Stub::new("builtin.stub");
    module.parameters = vec![ParameterDescriptor::toggle("on", "On", true)];
    let info = serde_json::to_value(ModuleInfo::of(&module)).unwrap();
    assert_eq!(
        info,
        json!({
            "id": "builtin.stub",
            "name": "Stub",
            "category": "intensity",
            "workflowStep": "stretch",
            "icon": "invert",
            "supportsMask": true,
            "hasOwnWindow": false,
            "previewsFullResolutionRegion": false,
            "previewsZoomedRegion": false,
            "showsChannelTiles": false,
            "parameters": [{
                "id": "on", "label": "On", "kind": {"type": "toggle"}, "default": {"toggle": true},
            }],
        })
    );
    assert_eq!(registry(&["a", "b"]).infos().len(), 2);
}
