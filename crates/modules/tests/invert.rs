//! Port of `InvertModuleTests` (ModuleTests.swift).

use stack_core::{ImageBuffer, ParameterValues, ProcessingModule};
use stack_modules::InvertModule;

#[test]
fn mirrors_pixel_values() {
    let image = ImageBuffer::new(3, 1, 1, vec![0.0, 0.25, 1.0]).unwrap();
    let result = InvertModule::new()
        .apply(&image, &ParameterValues::new())
        .unwrap();
    assert_eq!(result.pixels(), [1.0, 0.75, 0.0]);
}

#[test]
fn has_no_parameters_and_the_swift_id() {
    let module = InvertModule::new();
    assert_eq!(module.id(), "builtin.invert");
    assert!(module.parameters().is_empty());
}
